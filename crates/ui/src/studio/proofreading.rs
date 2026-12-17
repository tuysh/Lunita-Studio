//! On-demand spelling review. The inspector’s layout and the
//! writer's choice of live underlines survive opening and closing this panel.
mod dictionary;
mod scan;
mod view;

use super::{Mode, Studio};
use crate::{
    editor::{Advice, Command, Target},
    widgets::content_size,
};
use gpui_kit::{App, FocusHandle, KeyDownEvent, ScrollHandle, Task, Window, prelude::*};
use lunita_application::{Finding, ReviewScope};
use lunita_domain::{Document, Id, Selection};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

struct Job {
    cancel: Arc<AtomicBool>,
    _task: Task<()>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

enum Stage {
    Loading(bool),
    Checking {
        job: Job,
        position: usize,
        count: usize,
    },
    Failed(String),
    Suggest(Advice),
    Clean,
    Paused,
}

#[derive(Clone, Copy)]
struct LastEdit {
    target: Target,
    redo: bool,
}

pub(super) struct Review {
    scope: ReviewScope,
    focus: FocusHandle,
    scroll: ScrollHandle,
    target: Option<Target>,
    stage: Stage,
    dictionary: Option<dictionary::Dictionary>,
    choice: usize,
    undo: Option<LastEdit>,
    wrap_note: Option<&'static str>,
}

impl Review {
    fn paused(cx: &mut App) -> Self {
        Self {
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            target: None,
            scope: ReviewScope::Scene,
            stage: Stage::Paused,
            dictionary: None,
            choice: 0,
            undo: None,
            wrap_note: None,
        }
    }
}

impl Studio {
    pub(super) fn close_review(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.end_review(cx);
        self.force_panel = false;
        self.focus_content(w, cx);
        cx.notify();
    }

    // Show the retry affordance in the same place as the loading indicator.
    // A closed review leaves the ordinary file notice in charge.
    pub(super) fn report_load_error(&mut self, problem: String) {
        if let Some(r) = &mut self.review
            && matches!(r.stage, Stage::Loading(_))
        {
            r.stage = Stage::Failed(problem);
        } else {
            self.notice = Some(problem);
        }
    }

    pub(super) fn resume_review(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(Review {
            stage: Stage::Loading(forward),
            ..
        }) = &self.review
        {
            self.review_step(*forward, w, cx);
        }
    }

    pub(super) fn review_step(&mut self, forward: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.in_trash(cx) || self.editor.read(cx).read_only(cx) {
            return;
        }
        if self.focus_mode || self.plan.mode != Mode::Write {
            self.mode(Mode::Write, w, cx);
        }
        let editor = self.editor.read(cx);
        let selection = editor.position();
        let target = editor.spelling_target(cx);
        let current = self.review.as_ref().is_some_and(|r| {
            matches!(&r.stage, Stage::Suggest(a) if r.target == target && a.issue.range == selection.range())
        });
        let from = if current && forward {
            selection.range().end
        } else {
            selection.range().start
        };
        self.seek_review(from, forward, !current, w, cx);
    }

    pub(super) fn show_dictionary(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.in_trash(cx) || self.editor.read(cx).read_only(cx) {
            return;
        }
        if self.focus_mode || self.plan.mode != Mode::Write {
            self.mode(Mode::Write, w, cx);
        }
        self.review.get_or_insert_with(|| Review::paused(cx));
        self.open_dictionary(0, w, cx);
    }

    fn seek_review(
        &mut self,
        from: usize,
        forward: bool,
        include: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let review = self.review.get_or_insert_with(|| Review::paused(cx));
        review.dictionary = None;
        review.scroll = ScrollHandle::new();
        review.focus.focus(w, cx);
        review.choice = 0;
        review.wrap_note = None;
        cx.notify();
        let editor = self.editor.read(cx);
        review.target = editor.spelling_target(cx);
        let Some(target) = review.target else {
            review.stage = if self.book.read(cx).current().is_none() {
                Stage::Loading(forward)
            } else {
                Stage::Paused
            };
            self.load_selected(w, cx);
            return;
        };
        let book = self.book.read(cx);
        let route = book.review_route(review.scope, from, forward, include);
        let request = scan::Request {
            start: target,
            selection: editor.position(),
            revision: book.revision(),
            wrap_note: (!include).then_some(if forward {
                "La revisión continúa desde el principio."
            } else {
                "La revisión continúa desde el final."
            }),
            cancelled: Arc::new(AtomicBool::new(false)),
        };
        review.stage = request.start(route, self.io.clone(), w, cx);
    }

    /// Reuse the scanned body. No duplicate disk request or visit to
    /// intermediate scenes, even when the tree is collapsed.
    fn review_scene(
        &mut self,
        id: Id,
        body: Option<Document>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let review = self.review.take();
        if let Some(body) = body {
            self.book.update(cx, |b, _| {
                if b.draft(id).is_none()
                    && let Ok(Some(load)) = b.select(id)
                {
                    b.loaded(load, body);
                }
            });
        }
        self.select(id, w, cx);
        self.review = review;
        if let Some(r) = &self.review {
            r.focus.focus(w, cx);
        }
    }

    pub(super) fn end_review(&mut self, cx: &mut Context<Self>) {
        if self.review.take().is_some() {
            self.book.update(cx, |b, _| b.keep_review_undo(None));
        }
    }

    pub(super) fn pause_stale_review(&mut self, cx: &App) {
        if let Some(r) = &mut self.review
            && r.target != self.editor.read(cx).spelling_target(cx)
        {
            r.stage = Stage::Paused;
        }
    }

    fn review_apply(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(r) = &mut self.review else {
            return;
        };
        let Stage::Suggest(a) = &r.stage else {
            return;
        };
        if r.dictionary.is_some() || self.editor.read(cx).position().range() != a.issue.range {
            return;
        }
        let Some(target) = r.target else {
            return;
        };
        if self
            .editor
            .update(cx, |e, cx| a.apply(target, index, e, w, cx))
        {
            r.undo = self
                .editor
                .read(cx)
                .spelling_target(cx)
                .map(|target| LastEdit {
                    target,
                    redo: false,
                });
            self.book
                .update(cx, |book, _| book.keep_review_undo(Some(target.id)));
            let from = a.issue.edit_range().start + a.options[index].chars().count();
            self.seek_review(from, true, false, w, cx);
        }
    }

    fn review_omit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(Review {
            stage: Stage::Suggest(a),
            target: Some(target),
            dictionary: None,
            ..
        }) = &self.review
        else {
            return;
        };
        let end = a.issue.range.end;
        if self.editor.read(cx).position().range() == a.issue.range
            && self
                .editor
                .update(cx, |e, cx| e.ignore_once(*target, &a.issue, cx))
        {
            self.editor
                .update(cx, |e, cx| e.select(Selection::caret(end), w, cx));
            self.seek_review(end, true, false, w, cx);
        }
    }

    fn review_word(&mut self, remember: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(Review {
            stage: Stage::Suggest(advice),
            target: Some(target),
            dictionary: None,
            ..
        }) = &self.review
        else {
            return;
        };
        let editor = self.editor.read(cx);
        if advice.issue.finding != Finding::Spelling
            || editor.spelling_target(cx) != Some(*target)
            || editor.position().range() != advice.issue.range
        {
            return;
        }
        let from = advice.issue.range.end;
        let word = advice.word.clone();
        let previous = *target;
        self.word(&word, remember, w, cx);
        if self.editor.read(cx).spelling_target(cx) != Some(previous) {
            self.editor
                .update(cx, |e, cx| e.select(Selection::caret(from), w, cx));
            self.seek_review(from, true, false, w, cx);
        }
    }

    fn review_history(&mut self, command: Command, w: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.review.as_ref().and_then(|r| r.undo) else {
            return;
        };
        if edit.redo != matches!(command, Command::Redo)
            || !edit.target.matches_text(self.book.read(cx))
            || self.editor.read(cx).read_only(cx)
        {
            return;
        }
        if self.editor.read(cx).id != edit.target.id {
            self.review_scene(edit.target.id, None, w, cx);
        }
        self.editor.update(cx, |e, cx| e.command(command, w, cx));
        if let Some(review) = &mut self.review {
            review.undo = self
                .editor
                .read(cx)
                .spelling_target(cx)
                .map(|target| LastEdit {
                    target,
                    redo: !edit.redo,
                });
        }
        self.seek_review(
            self.editor.read(cx).position().range().start,
            true,
            true,
            w,
            cx,
        );
    }

    fn review_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let Some(r) = &mut self.review else {
            return;
        };
        if r.dictionary.is_some() || !r.focus.is_focused(w) {
            return;
        }
        let m = e.keystroke.modifiers;
        if m.alt || m.platform || m.function {
            return;
        }
        match (m.control, m.shift, e.keystroke.key.as_str()) {
            (true, false, "z") => self.review_history(Command::Undo, w, cx),
            (true, true, "z") | (true, false, "y") => self.review_history(Command::Redo, w, cx),
            (false, false, "enter") => {
                let choice = r.choice;
                self.review_apply(choice, w, cx);
            }
            (false, false, "down" | "up") => {
                if let Stage::Suggest(a) = &r.stage
                    && !a.options.is_empty()
                {
                    let n = a.options.len();
                    r.choice = (r.choice + if e.keystroke.key == "down" { 1 } else { n - 1 }) % n;
                    if content_size(w).height / w.rem_size() < 25. {
                        r.scroll.set_offset(gpui_kit::point(
                            gpui_kit::px(0.),
                            -w.rem_size() * (r.choice as f32 * 2.25),
                        ));
                    }
                    cx.notify();
                }
            }
            (false, false, "left" | "right") => self.review_step(e.keystroke.key == "right", w, cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}
