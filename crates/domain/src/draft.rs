use crate::document::CommentMapping;
use crate::{Document, InvalidSpan, Mark, Replacement, Span, Style};
use std::{collections::VecDeque, ops::Range};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Selection {
    pub anchor: usize,
    pub head: usize,
}

impl Selection {
    pub fn caret(at: usize) -> Self {
        Self {
            anchor: at,
            head: at,
        }
    }
    pub fn range(self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }
    pub fn is_empty(self) -> bool {
        self.anchor == self.head
    }
    pub fn clamp(self, len: usize) -> Self {
        Self {
            anchor: self.anchor.min(len),
            head: self.head.min(len),
        }
    }
}

#[derive(Clone, Debug, Default)]
struct State {
    body: Document,
    selected: Selection,
    pending: Option<Style>,
}

/// A replacement in character coordinates. An inactive view can follow
/// changes without diffing or copying the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Splice {
    start: usize,
    removed: usize,
    inserted: usize,
}
impl Splice {
    fn new(range: Range<usize>, inserted: usize) -> Self {
        Self {
            start: range.start,
            removed: range.len(),
            inserted,
        }
    }
    fn inverse(self) -> Self {
        Self {
            removed: self.inserted,
            inserted: self.removed,
            ..self
        }
    }
    // Joined typing is contiguous. Preedit replaces the previous candidate.
    fn then(self, next: Self) -> Self {
        let start = self.start.min(next.start);
        let end = self.start
            + self.removed
            + (next.start + next.removed).saturating_sub(self.start + self.inserted);
        let new_end = next.start
            + next.inserted
            + (self.start + self.inserted).saturating_sub(next.start + next.removed);
        Self {
            start,
            removed: end - start,
            inserted: new_end - start,
        }
    }
    pub fn map(self, at: usize) -> usize {
        if at <= self.start {
            at
        } else {
            self.start + self.inserted + at.saturating_sub(self.start + self.removed)
        }
    }
    /// Reuse an annotation only if neither its contents nor its word
    /// boundaries were touched. A subsequent scan validates the full window.
    pub fn untouched(self, range: Range<usize>) -> Option<Range<usize>> {
        (range.end < self.start || range.start > self.start + self.removed)
            .then(|| self.map(range.start)..self.map(range.end))
    }

    /// Insertion at either edge stays outside the passage. An exact
    /// replacement keeps the comment. A wider deletion leaves it detached.
    pub(crate) fn follow_range(self, range: Range<usize>) -> Option<Range<usize>> {
        let cut = self.start + self.removed;
        let end = self.start + self.inserted;
        if cut <= range.start {
            return Some(end + (range.start - cut)..end + (range.end - cut));
        }
        if self.start >= range.end {
            return Some(range);
        }
        let from = if self.start < range.start {
            end
        } else {
            range.start
        };
        let to = if cut > range.end {
            self.start
        } else {
            end + (range.end - cut)
        };
        (from < to).then_some(from..to)
    }
    pub fn map_selection(self, sel: Selection) -> Selection {
        Selection {
            anchor: self.map(sel.anchor),
            head: self.map(sel.head),
        }
    }
}

#[derive(Debug)]
struct Step {
    splice: Option<Splice>,
    before: State,
    comments: crate::Comments,
    cost: usize,
}

/// History shares Rope nodes. The cost cap accounts for changed text and style runs.
#[derive(Default, Debug)]
pub struct Draft {
    current: State,
    comments: crate::Comments,
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    cost: usize,
    join_typing: bool,
    last_splice: Option<Splice>,
    revision: u64,
}

impl Draft {
    pub fn new(body: Document) -> Self {
        Self {
            current: State {
                body,
                ..Default::default()
            },
            ..Default::default()
        }
    }
    pub fn comments(&self) -> &crate::Comments {
        &self.comments
    }
    pub fn sync_comments(&mut self, comments: &crate::Comments) {
        if !self.comments.same_version(comments) {
            self.comments = comments.clone();
            self.join_typing = false;
        }
    }
    pub fn body(&self) -> &Document {
        &self.current.body
    }
    pub fn selection(&self) -> Selection {
        self.current.selected
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn has_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn has_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn estimated_bytes(&self) -> usize {
        self.body().bytes()
            + self.body().picture_bytes(0..self.body().len())
            + std::mem::size_of_val(self.body().spans())
            + self.cost
            + (self.undo.len() + self.redo.len() + 1) * 2048
    }
    pub fn select(&mut self, selection: Selection) {
        let selection = selection.clamp(self.body().len());
        if self.current.selected != selection {
            self.current.pending = None;
            self.join_typing = false;
            self.current.selected = selection;
        }
    }

    pub fn style(&self) -> Style {
        let selection = self.selection();
        let pos = selection.range().start;
        if selection.is_empty() {
            self.current
                .pending
                .unwrap_or_else(|| self.body().style_at(pos.saturating_sub(1)))
        } else {
            self.body().style_at(pos)
        }
    }

    pub fn last_splice(&self) -> Option<Splice> {
        self.last_splice
    }

    fn checkpoint(&mut self, changed: usize, join: bool, splice: Option<Splice>) {
        let changed = changed
            + splice.map_or(0, |s| {
                self.body().picture_bytes(s.start..s.start + s.removed)
            });
        self.last_splice = splice;
        let mut movement = splice;
        self.revision += 1;
        self.cost -= self.redo.iter().map(|step| step.cost).sum::<usize>();
        self.redo.clear();
        if join
            && self.join_typing
            && let Some(step) = self.undo.back_mut()
        {
            if let (Some(old), Some(new)) = (step.splice, splice) {
                step.splice = Some(old.then(new));
                // When retyping a selection or composing a character, follow
                // the replacement as one word, not just its first keystroke.
                if old.removed > 0 && !step.comments.all().is_empty() {
                    self.comments = step.comments.clone();
                    movement = step.splice;
                }
            }
            step.cost += changed;
            self.cost += changed;
        } else {
            let cost = changed
                + std::mem::size_of_val(self.body().spans())
                + self.comments.history_bytes();
            self.undo.push_back(Step {
                before: self.current.clone(),
                comments: self.comments.clone(),
                splice,
                cost,
            });
            self.cost += cost;
        }
        if let Some(delta) = movement {
            self.comments.follow(delta);
        }
        self.join_typing = join;
        while self.undo.len() > 1 && (self.undo.len() > 200 || self.cost > 8 * 1024 * 1024) {
            if let Some(old) = self.undo.pop_front() {
                self.cost -= old.cost;
            }
        }
    }

    pub fn toggle(&mut self, mark: Mark) {
        let selection = self.selection();
        if selection.is_empty() {
            let style = self.style();
            self.current.pending = Some(style.with(mark, !style.has(mark)));
            self.join_typing = false;
        } else {
            let range = selection.range();
            let on = self
                .body()
                .runs(range.clone())
                .iter()
                .any(|s| !s.style().has(mark));
            self.checkpoint(0, false, None);
            self.current.body.format(range, mark, on);
        }
    }

    /// One paste, newline or selection replacement is always one undo step.
    pub fn insert(&mut self, text: &str, typing: bool) {
        let len = text.chars().count();
        self.insert_parts(text, typing, len, self.style().cover(len));
    }

    /// Insert a standalone figure without consuming selected prose.
    pub fn insert_picture(&mut self, image: crate::Illustration) {
        let at = self.selection().head;
        self.select(Selection::caret(at));
        let prefix = at > 0 && self.body().char_at(at - 1) != Some('\n');
        let mut text = String::new();
        if prefix {
            text.push('\n');
        }
        text.push(crate::OBJECT);
        if self.body().char_at(at) != Some('\n') {
            text.push('\n');
        }
        self.insert_parts(&text, false, text.chars().count(), vec![]);
        self.current
            .body
            .attach(at + usize::from(prefix), image)
            .expect("new object");
        self.current.selected = Selection::caret(at + usize::from(prefix) + 2);
        self.current.pending = None;
    }

    /// A layout edit never splices text or changes the shared image data.
    pub fn format_picture(&mut self, layout: crate::PictureLayout) {
        let range = self.selection().range();
        if range.len() != 1
            || self
                .body()
                .pictures()
                .get(&range.start)
                .is_none_or(|p| p.layout == layout)
        {
            return;
        }
        self.checkpoint(0, false, None);
        self.current.body.set_picture_layout(range.start, layout);
    }

    /// The local clipboard holds a validated document with relative offsets.
    pub fn paste_document(&mut self, fragment: &Document) {
        let at = self.selection().range().start;
        self.insert_parts(
            &fragment.text(),
            false,
            fragment.len(),
            fragment.spans().to_vec(),
        );
        for (&pos, image) in fragment.pictures() {
            self.current
                .body
                .attach(at + pos, image.clone())
                .expect("copied object");
        }
        self.current.pending = None;
    }

    /// Replace a verified word (or remove its duplicate) as an independent
    /// undo step. A delimiter just typed after it keeps its own text and style.
    pub fn correct(&mut self, range: Range<usize>, expected: &str, replacement: &str) -> bool {
        if range.is_empty()
            || range.end > self.body().len()
            || expected == replacement
            || self.body().slice(range.clone()) != expected
        {
            return false;
        }
        let len = replacement.chars().count();
        let splice = Splice::new(range.clone(), len);
        let mut selection = splice.map_selection(self.selection());
        if !self.selection().is_empty() && self.selection().range() == range {
            selection = Selection::caret(range.start + len);
        }
        // Keep the unchanged suffix aligned even when the fix inserts a
        // missing letter at the front. New letters inherit the adjacent run.
        let suffix = expected
            .chars()
            .rev()
            .zip(replacement.chars().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let mut spans = Vec::new();
        if !self.body().spans().is_empty() {
            for i in 0..len {
                let source = if i >= len - suffix {
                    range.end - (len - i)
                } else {
                    (range.start + i).min(range.end - 1)
                };
                let style = self.body().style_at(source);
                if style != Style::default() {
                    spans.push(Span::new(i..i + 1, style));
                }
            }
        }
        self.checkpoint(expected.len() + replacement.len(), false, Some(splice));
        self.current
            .body
            .replace_parts(range, replacement, len, spans);
        self.current.selected = selection;
        true
    }

    /// Paste a rich fragment from another scene in a single undo step.
    /// Reject bad metadata before touching the selection or history.
    pub fn paste_formatted(&mut self, text: &str, spans: Vec<Span>) -> Result<(), InvalidSpan> {
        let len = text.chars().count();
        Document::validate(len, &spans)?;
        self.insert_parts(text, false, len, spans);
        self.current.pending = None;
        Ok(())
    }

    fn insert_parts(&mut self, text: &str, typing: bool, len: usize, spans: Vec<Span>) {
        let selection = self.selection().range();
        if selection.is_empty() && text.is_empty() {
            return;
        }
        let cost = self.body().byte(selection.end) - self.body().byte(selection.start) + text.len();
        let word = typing && text.len() <= 4 && !text.chars().any(char::is_whitespace);
        self.checkpoint(
            cost,
            word && selection.is_empty(),
            Some(Splice::new(selection.clone(), len)),
        );
        // A replacement starts a new step. The rest of the typed word belongs to it.
        self.join_typing = word;
        let end = self.current.body.replace_parts(selection, text, len, spans);
        self.current.selected = Selection::caret(end);
    }

    /// Replace a marked range from an input method. Intermediate spelling
    /// candidates and the final commit form a single undo step.
    pub fn compose(&mut self, range: Range<usize>, text: &str, continuing: bool) {
        if range.start > range.end
            || range.end > self.body().len()
            || range.is_empty() && text.is_empty()
        {
            return;
        }
        let style = self.style();
        let cost = self.body().byte(range.end) - self.body().byte(range.start) + text.len();
        self.join_typing = continuing;
        self.checkpoint(
            cost,
            continuing,
            Some(Splice::new(range.clone(), text.chars().count())),
        );
        self.join_typing = false;
        let end = self.current.body.replace(range, text, style);
        self.current.selected = Selection::caret(end);
    }

    pub fn erase(&mut self, forward: bool, by_word: bool) {
        if !self.selection().is_empty() {
            self.insert("", false);
            return;
        }
        let head = self.selection().head;
        let to = if by_word {
            self.body().word_boundary(head, forward)
        } else {
            self.body().boundary(head, forward)
        };
        if head == to {
            return;
        }
        self.checkpoint(
            self.body().byte(head).abs_diff(self.body().byte(to)),
            false,
            Some(Splice::new(head.min(to)..head.max(to), 0)),
        );
        let start = head.min(to);
        self.current
            .body
            .replace(start..head.max(to), "", Style::default());
        self.current.selected = Selection::caret(start);
        self.current.pending = None;
    }

    /// Accept a prepared replacement only against its original text and styles.
    /// Skip the undo step if the spelling was already exact.
    pub fn apply_replacement(&mut self, edit: Replacement) -> bool {
        let matches_comments = match &edit.tracked {
            CommentMapping::Single => true,
            CommentMapping::Empty => self.comments.all().is_empty(),
            CommentMapping::Projected(before, _) => before == &self.comments,
        };
        if !matches_comments || !self.body().same_source(&edit.before) {
            return false;
        }
        if edit.changed {
            let cost = edit.before.byte(edit.replaced.end) - edit.before.byte(edit.replaced.start)
                + (edit.after.byte(edit.replaced.start + edit.inserted)
                    - edit.after.byte(edit.replaced.start));
            self.checkpoint(cost, false, Some(Splice::new(edit.replaced, edit.inserted)));
            if let CommentMapping::Projected(_, mapped) = edit.tracked {
                self.comments = mapped;
            }
            self.current = State {
                body: edit.after,
                selected: Selection::caret(edit.caret),
                pending: None,
            };
        }
        true
    }

    pub fn restore(&mut self, body: Document) {
        let same_text = !self.comments.all().is_empty() && self.body().same_text(&body);
        let comments = self.comments.clone();
        self.checkpoint(
            self.body().bytes() + body.bytes(),
            false,
            Some(Splice::new(0..self.body().len(), body.len())),
        );
        if same_text {
            self.comments = comments;
        } else {
            self.comments.detach();
        }
        self.current = State {
            body,
            ..Default::default()
        };
    }

    fn swap(&mut self, mut step: Step) -> Step {
        std::mem::swap(&mut self.current, &mut step.before);
        if let Some(edit) = step.splice {
            let current = self.comments.clone();
            self.comments.restore_ranges(&step.comments, edit.inverse());
            step.comments = current;
        }
        step.splice = step.splice.map(Splice::inverse);
        self.last_splice = step.splice;
        self.revision += 1;
        self.join_typing = false;
        step
    }

    pub fn undo(&mut self) {
        if let Some(step) = self.undo.pop_back() {
            let back = self.swap(step);
            self.redo.push(back);
        }
    }
    pub fn redo(&mut self) {
        if let Some(step) = self.redo.pop() {
            let back = self.swap(step);
            self.undo.push_back(back);
        }
    }
}
