use crate::{Document, Mark, Style};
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

#[derive(Debug)]
struct Step {
    before: State,
    cost: usize,
}

/// History shares Rope nodes. The cost cap accounts for changed text and style runs.
#[derive(Default, Debug)]
pub struct Draft {
    current: State,
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    cost: usize,
    join_typing: bool,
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

    fn checkpoint(&mut self, changed: usize, join: bool) {
        self.revision += 1;
        self.cost -= self.redo.iter().map(|step| step.cost).sum::<usize>();
        self.redo.clear();
        if join
            && self.join_typing
            && let Some(step) = self.undo.back_mut()
        {
            step.cost += changed;
            self.cost += changed;
        } else {
            let cost = changed + std::mem::size_of_val(self.body().spans());
            self.undo.push_back(Step {
                before: self.current.clone(),
                cost,
            });
            self.cost += cost;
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
            self.checkpoint(0, false);
            self.current.body.format(range, mark, on);
        }
    }

    /// One paste, newline or selection replacement is always one undo step.
    pub fn insert(&mut self, text: &str, typing: bool) {
        let selection = self.selection().range();
        if selection.is_empty() && text.is_empty() {
            return;
        }
        let style = self.style();
        let cost = self.body().byte(selection.end) - self.body().byte(selection.start) + text.len();
        let join = typing
            && selection.is_empty()
            && text.len() <= 4
            && !text.chars().any(char::is_whitespace);
        self.checkpoint(cost, join);
        let end = self.current.body.replace(selection, text, style);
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
        self.checkpoint(cost, continuing);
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
        self.checkpoint(self.body().byte(head).abs_diff(self.body().byte(to)), false);
        let start = head.min(to);
        self.current
            .body
            .replace(start..head.max(to), "", Style::default());
        self.current.selected = Selection::caret(start);
        self.current.pending = None;
    }

    pub fn restore(&mut self, body: Document) {
        self.checkpoint(self.body().bytes() + body.bytes(), false);
        self.current = State {
            body,
            ..Default::default()
        };
    }

    fn swap(&mut self, mut step: Step) -> Step {
        std::mem::swap(&mut self.current, &mut step.before);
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
