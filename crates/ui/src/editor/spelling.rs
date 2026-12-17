//! The editor owns only annotations for the visible pages. They are never
//! stored as document styling or copied into the clipboard.
use super::{Editor, Frame, Page, continuous::Spread};
use gpui_kit::{App, AppContext, Context, Task, Window};
use lunita_application::Issue;
use lunita_domain::{Id, Splice};
use std::{ops::Range, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target {
    pub id: Id,
    revision: u64,
    vocabulary: u64,
}

impl Target {
    pub(crate) fn matches_text(self, book: &lunita_application::Workspace) -> bool {
        book.draft(self.id)
            .is_some_and(|d| d.revision() == self.revision)
    }
}

#[derive(Clone, PartialEq, Eq)]
struct Area {
    target: Target,
    range: Range<usize>,
}

#[derive(Default)]
pub(super) struct Live {
    wanted: Vec<Area>,
    task: Option<Task<()>>,
    marks: Vec<(Target, Vec<Issue>)>,
}

impl Live {
    pub(super) fn edited(&mut self, id: Id, change: Option<Splice>) {
        self.task = None;
        self.wanted.clear();
        for (target, issues) in &mut self.marks {
            if target.id != id {
                continue;
            }
            target.revision += 1;
            if let Some(splice) = change {
                issues.retain_mut(|issue| issue.follow(splice));
            }
        }
    }
}

impl Editor {
    fn target_for(&self, id: Id, cx: &App) -> Option<Target> {
        let book = self.book.read(cx);
        Some(Target {
            id,
            revision: book.draft(id)?.revision(),
            vocabulary: book.spelling_revision(),
        })
    }

    pub(crate) fn spelling_target(&self, cx: &App) -> Option<Target> {
        if self.read_only(cx) || self.marked.is_some() {
            return None;
        }
        self.target_for(self.id, cx)
    }

    pub(super) fn issue_at(&self, id: Id, at: usize, cx: &App) -> Option<&Issue> {
        let target = self.target_for(id, cx)?;
        let (_, issues) = self.live.marks.iter().find(|(key, _)| *key == target)?;
        issues
            .iter()
            .find(|issue| issue.range.start <= at && at <= issue.range.end)
    }

    pub(super) fn request_spelling(&mut self, spread: &Spread, w: &Window, cx: &mut Context<Self>) {
        if !self.prefs.spelling || self.read_only(cx) {
            self.live = Live::default();
            return;
        }
        if self.marked.is_some() {
            return;
        }
        let areas = std::iter::once((self.id, &spread.current))
            .chain(spread.others.iter().map(|(id, _, f)| (*id, f)))
            .filter_map(|(id, frame)| {
                let range = frame.visible_range();
                if range.is_empty() {
                    return None;
                }
                Some(Area {
                    target: self.target_for(id, cx)?,
                    range,
                })
            })
            .collect::<Vec<_>>();
        if areas == self.live.wanted {
            return;
        }
        self.live.task = None;
        self.live.wanted = areas.clone();
        if areas.is_empty() {
            self.live.marks.clear();
            return;
        }
        let owner = cx.weak_entity();
        w.defer(cx, move |_, cx| {
            _ = owner.update(cx, |editor, cx| {
                if editor.live.wanted == areas {
                    editor.scan(areas, cx);
                }
            });
        });
    }

    fn scan(&mut self, areas: Vec<Area>, cx: &mut Context<Self>) {
        self.live.task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(220))
                .await;
            let Ok(Some(inputs)) = this.read_with(cx, |editor, cx| {
                if editor.live.wanted != areas || editor.marked.is_some() {
                    return None;
                }
                let book = editor.book.read(cx);
                let inputs = areas
                    .iter()
                    .filter_map(|area| {
                        Some((
                            area.clone(),
                            book.draft(area.target.id)?.body().clone(),
                            book.proofreader_for(area.target.id, &editor.speller),
                        ))
                    })
                    .collect::<Vec<_>>();
                Some(inputs)
            }) else {
                return;
            };
            let marks = cx
                .background_spawn(async move {
                    inputs
                        .into_iter()
                        .map(|(area, doc, reader)| {
                            let issues = reader.issues(&doc, area.range);
                            (area.target, issues)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            _ = this.update(cx, |editor, cx| {
                if editor.live.wanted != areas
                    || marks
                        .iter()
                        .any(|(target, _)| editor.target_for(target.id, cx) != Some(*target))
                {
                    return;
                }
                let repaint = marks != editor.live.marks
                    && (marks.iter().any(|(_, v)| !v.is_empty())
                        || editor.live.marks.iter().any(|(_, v)| !v.is_empty()));
                editor.live.marks = marks;
                if repaint {
                    cx.notify();
                }
            });
        }));
    }

    pub(super) fn paint_issues(
        &self,
        id: Id,
        page: &Page,
        frame: &Frame,
        w: &mut Window,
        cx: &App,
    ) {
        if !page.prefs.spelling || page.read_only || page.marked.is_some() {
            return;
        }
        if let Some((_, issues)) = self
            .live
            .marks
            .iter()
            .find(|(target, _)| target.id == id && self.target_for(id, cx) == Some(*target))
            && !issues.is_empty()
        {
            frame.underline(&page.doc, issues, w, cx);
        }
    }

    /// Typed whitespace commits a complete token. Paste, marked IME text,
    /// navigation, selection replacement and undo never arm a correction.
    pub(super) fn typed(&mut self, text: &str, w: &mut Window, cx: &mut Context<Self>) {
        if self.read_only(cx) {
            return;
        }
        let position = self.position();
        let at = position.head;
        let enabled = self.prefs.autocorrect && position.is_empty() && self.marked.is_none();
        let armed = enabled && self.typed_end == Some(at);
        let fix = if armed && matches!(text, " " | "\n") {
            let book = self.book.read(cx);
            book.draft(self.id).and_then(|draft| {
                let doc = draft.body();
                let (range, to) = book.proofreader(&self.speller).automatic(doc, at)?;
                let word = doc.slice(range.clone());
                Some((range, word, to))
            })
        } else {
            None
        };
        self.change(|draft| draft.insert(text, true), w, cx);
        if let Some((range, before, after)) = fix {
            self.change(
                |draft| {
                    draft.correct(range, &before, &after);
                },
                w,
                cx,
            );
            self.recent_fix = Some((before, after));
        } else if enabled
            && text.len() <= 4
            && text.chars().count() == 1
            && (text.starts_with(char::is_alphabetic)
                || (armed && !text.starts_with(char::is_whitespace)))
        {
            self.typed_end = Some(self.position().head);
        }
    }

    pub(crate) fn ignore_once(
        &mut self,
        target: Target,
        issue: &Issue,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.spelling_target(cx) != Some(target) {
            return false;
        }
        let changed = self.book.update(cx, |book, _| {
            book.ignore_once(target.id, target.revision, issue)
        });
        if changed {
            cx.emit(super::Event::Selection);
            cx.notify();
        }
        changed
    }

    pub(crate) fn correct(
        &mut self,
        target: Target,
        area: Range<usize>,
        before: &str,
        after: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.spelling_target(cx) != Some(target) {
            return false;
        }
        let mut changed = false;
        self.change(
            |draft| {
                changed = draft.correct(area, before, after);
            },
            w,
            cx,
        );
        changed
    }
}
