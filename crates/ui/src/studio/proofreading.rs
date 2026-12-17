//! On-demand spelling review. The inspector’s layout and the
//! writer's choice of live underlines survive opening and closing this panel.
use super::{Mode, Studio, forms};
use crate::{
    editor::{Advice, Command, Target},
    theme,
    widgets::*,
};
use gpui_kit::{
    AnyElement, App, FocusHandle, FontWeight, HighlightStyle, KeyDownEvent, Role, ScrollHandle,
    StyledText, Task, TestSupportExt as _, Window,
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
        checkbox::Checkbox,
        h_flex,
        menu::{DropdownMenu, PopupMenuItem},
        scroll::ScrollableElement as _,
        v_flex,
    },
    div,
    prelude::*,
};
use lunita_application::{Failure, Finding, ReviewScope, Workspace};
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
        _job: Job,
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
    dictionary: Option<usize>,
    choice: usize,
    undo: Option<LastEdit>,
    wrapped: bool,
}

impl Studio {
    pub(super) fn close_review(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.end_review(cx);
        self.force_panel = false;
        self.focus_content(w, cx);
        cx.notify();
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

    fn seek_review(
        &mut self,
        from: usize,
        forward: bool,
        include: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let review = self.review.get_or_insert_with(|| Review {
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            target: None,
            scope: ReviewScope::Scene,
            stage: Stage::Paused,
            dictionary: None,
            choice: 0,
            undo: None,
            wrapped: false,
        });
        review.dictionary = None;
        review.scroll = ScrollHandle::new();
        review.focus.focus(w, cx);
        review.choice = 0;
        review.wrapped = false;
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
        let position = editor.position();
        let book = self.book.read(cx);
        let route = book.review_route(review.scope, from, forward, include);
        let count = route.len();
        let revision = book.revision();
        let io = self.io.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&cancel);
        let job = cx.spawn_in(w, async move |this, cx| {
            let mut result=Ok(None);
            let mut progress = cx.background_executor().now();
            for (number, section) in route.into_iter().enumerate() {
                if flag.load(Ordering::Relaxed) {return;}
                let id=section.id;
                let Ok(Some((reader, cached))) = this.read_with(cx, |s,cx| {
                    let book=s.book.read(cx);
                    let editor=s.editor.read(cx);
                    if book.revision() != revision || editor.spelling_target(cx)!=Some(target) || editor.position()!=position {
                        return None;
                    }
                    Some((book.proofreader_for(id,&editor.speller),book.draft(id).map(|d|d.body().clone())))
                }) else { break; };
                if cx.background_executor().now().saturating_duration_since(progress) > std::time::Duration::from_millis(180) {
                    progress = cx.background_executor().now();
                    _=this.update(cx,|s,cx|{
                        if let Some(Review{stage:Stage::Checking{position,..},..})=&mut s.review {
                            *position=number+1;
                            cx.notify();
                        }
                    });
                }
                let doc = match cached {
                    Some(doc) => doc,
                    None => match io.run(move|repo|repo.load(id)).await {
                        Ok(doc)=>doc,
                        Err(err)=>{result=Err(err.to_string());break;}
                    }
                };
                let stopped = Arc::clone(&flag);
                let advice=cx.background_spawn(async move {
                    let issue=section.find(&reader,&doc, ||stopped.load(Ordering::Relaxed))?;
                    if stopped.load(Ordering::Relaxed){return None;}
                    let advice=Advice::prepare(&doc,&reader,issue);
                    Some((id,doc,advice,section.wrapped))
                }).await;
                if advice.is_some() {result=Ok(advice); break;}
            }

            _ = this.update_in(cx, |s, w, cx| {
                let Some(review)=&mut s.review else {return;};
                if review.target!=Some(target) || !matches!(&review.stage,Stage::Checking{_job,..} if Arc::ptr_eq(&_job.cancel,&flag)) {
                    return;
                }
                let editor = s.editor.read(cx);
                // Discard late answers even if the text happens to match again.
                if editor.spelling_target(cx)!=Some(target) || editor.position()!=position ||
                    s.book.read(cx).revision()!=revision || !review.focus.contains_focused(w,cx) {
                    review.stage=Stage::Paused;
                    cx.notify();
                    return;
                }
                match result {
                    Err(problem)=>review.stage=Stage::Failed(problem),
                    Ok(None)=>review.stage=Stage::Clean,
                    Ok(Some((id,body,advice,wrapped)))=>{
                        if id!=target.id {
                            s.review_scene(id,Some(body),w,cx);
                        }
                        let Some(review)=&mut s.review else {return;};
                        review.target=s.editor.read(cx).spelling_target(cx);
                        review.wrapped = wrapped && !include;
                        let range = &advice.issue.range;
                        s.editor.update(cx, |e, cx| {
                            e.select(Selection{anchor:range.start,head:range.end},w,cx);
                        });
                        review.stage=Stage::Suggest(advice);
                    }
                }
                cx.notify();
            });
        });
        review.stage = Stage::Checking {
            _job: Job { cancel, _task: job },
            position: 1,
            count,
        };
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

fn excerpt(doc: &Document, a: &Advice, compact: bool, cx: &App) -> StyledText {
    let area = &a.issue.range;
    let radius = if compact { 12 } else { 35 };
    let before = doc.slice(area.start.saturating_sub(radius)..area.start);
    let after = doc.slice(area.end..(area.end + radius).min(doc.len()));
    let left = before.rsplit('\n').next().unwrap_or_default().trim_start();
    let right = after.split('\n').next().unwrap_or_default().trim_end();
    let mut text = String::new();
    if area.start > radius && !before.contains('\n') {
        text.push('…');
        text.push_str(left.split_once(' ').map_or(left, |(_, s)| s));
    } else {
        text.push_str(left);
    }
    let start = text.len();
    text.push_str(&a.word);
    let end = text.len();
    if area.end + radius < doc.len() && !after.contains('\n') {
        text.push_str(right.rsplit_once(' ').map_or(right, |(s, _)| s));
        text.push('…');
    } else {
        text.push_str(right);
    }
    let t = cx.theme();
    StyledText::new(text).with_highlights([(
        start..end,
        HighlightStyle {
            font_weight: Some(FontWeight::SEMIBOLD),
            color: Some(t.sidebar_accent_foreground),
            background_color: Some(t.sidebar_accent),
            ..Default::default()
        },
    )])
}

fn divider(cx: &App) -> impl IntoElement {
    div().h_px().flex_none().bg(cx.theme().border).w_full()
}

fn message(id: &'static str, label: &'static str, cx: &App) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Label)
        .aria_label(label)
        .test_support()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(label)
}

impl Studio {
    fn scope_menu(&self, scope: ReviewScope, book: &Workspace, cx: &Context<Self>) -> AnyElement {
        let owner = cx.weak_entity();
        let can_change = book.project().root(book.selected()) == Some(Id::MANUSCRIPT);
        let label = if scope == ReviewScope::Scene {
            "Esta escena"
        } else {
            "Manuscrito"
        };
        Button::new("review-scope")
            .small()
            .ghost()
            .accessibility_label(format!("Revisar · {label}"))
            .tooltip(if can_change {
                "Alcance de la revisión"
            } else {
                "Solo se revisará este documento"
            })
            .label(if can_change { label } else { "Documento" })
            .when(can_change, |b| b.child(icon("chevron-down").size_3p5()))
            .disabled(!can_change)
            .dropdown_menu(move |m, w, _| {
                let mut menu = fit_menu(m, w).label("Revisar en español");
                for (choice, label) in [
                    (ReviewScope::Scene, "Esta escena"),
                    (ReviewScope::Manuscript, "Todo el manuscrito"),
                ] {
                    let owner = owner.clone();
                    menu = menu.item(PopupMenuItem::new(label).checked(scope == choice).on_click(
                        move |_, w, cx| {
                            _ = owner.update(cx, |s, cx| {
                                if let Some(review) = &mut s.review {
                                    review.scope = choice;
                                    let at = s.editor.read(cx).position().range().start;
                                    s.seek_review(at, true, true, w, cx);
                                }
                            });
                        },
                    ));
                }
                menu
            })
            .into_any_element()
    }

    fn review_undo_button(&self, edit: LastEdit, cx: &Context<Self>) -> Button {
        let title = &self
            .book
            .read(cx)
            .project()
            .node(edit.target.id)
            .expect("reviewed scene")
            .title;
        let (symbol, label, key, command) = if edit.redo {
            (
                "redo-2",
                "Rehacer corrección",
                "Ctrl+Mayús+Z",
                Command::Redo,
            )
        } else {
            ("undo-2", "Deshacer corrección", "Ctrl+Z", Command::Undo)
        };
        Button::new("review-undo")
            .small()
            .ghost()
            .icon(icon(symbol))
            .label(label)
            .tooltip(format!("{label} en «{title}» · {key}"))
            .on_click(cx.listener(move |s, _, w, cx| s.review_history(command, w, cx)))
    }

    fn spelling_settings(&self, count: usize, cx: &Context<Self>) -> AnyElement {
        let t = cx.theme();
        let live = Checkbox::new("live-spelling")
            .label("Subrayar al escribir")
            .checked(self.prefs.spelling)
            .on_change(cx.listener(|s, v: &bool, _, cx| s.preference(cx, |p| p.spelling = *v)));
        let automatic = Checkbox::new("automatic-spelling")
            .label("Autocorregir al escribir")
            .checked(self.prefs.autocorrect)
            .on_change(cx.listener(|s, v: &bool, _, cx| s.preference(cx, |p| p.autocorrect = *v)));
        let note = div()
            .text_size(tiny())
            .text_color(t.muted_foreground)
            .child(
                "Corrige erratas frecuentes al pulsar espacio o Intro. Ctrl+Z deshace el cambio.",
            );
        let dictionary = Button::new("review-dictionary")
            .ghost()
            .icon(icon("book-open-text"))
            .label(format!("Diccionario · {}", number(count)))
            .tooltip("Diccionario de esta historia")
            .on_click(cx.listener(|s, _, w, cx| s.open_dictionary(0, w, cx)));
        v_flex()
            .gap_3()
            .flex_none()
            .py_1()
            .child(live)
            .child(automatic)
            .child(note)
            .child(divider(cx))
            .child(dictionary)
            .into_any_element()
    }

    fn review_controls(
        &self,
        r: &Review,
        book: &Workspace,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let target = self.editor.read(cx).spelling_target(cx);
        h_flex()
            .w_full()
            .flex_none()
            .gap_1()
            .child(self.scope_menu(r.scope, book, cx))
            .child(div().flex_1())
            .child(
                tool(
                    "review-prev",
                    "chevron-left",
                    self.tip(super::PreviousIssue),
                )
                .small()
                .disabled(target.is_none())
                .on_click(cx.listener(|s, _, w, cx| s.review_step(false, w, cx))),
            )
            .child(
                tool(
                    "review-next",
                    "chevron-right",
                    self.tip(super::ReviewSpelling),
                )
                .small()
                .disabled(target.is_none())
                .on_click(cx.listener(|s, _, w, cx| s.review_step(true, w, cx))),
            )
    }

    pub(super) fn review_panel(&self, r: &Review, w: &Window, cx: &Context<Self>) -> AnyElement {
        let t = cx.theme();
        let book = self.book.read(cx);
        let count = book.project().vocabulary().words().len();
        let compact = content_size(w).height / w.rem_size() < 25. && r.dictionary.is_none();
        let header = h_flex()
            .flex_none()
            .border_b_1()
            .border_color(t.border)
            .when(compact, |v| {
                v.h_9().px_2().gap_1().child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.review_controls(r, book, cx)),
                )
            })
            .when(!compact, |v| {
                v.h_12()
                    .pl_4()
                    .pr_2()
                    .gap_2()
                    .child(icon("spell-check").text_color(t.primary))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Ortografía"),
                    )
                    .child(div().flex_1())
            })
            .child(
                tool("close-review", "x", "Cerrar revisión · Esc")
                    .when(compact, |b| b.small())
                    .on_click(cx.listener(|s, _, w, cx| s.close_review(w, cx))),
            );
        let body = if let Some(page) = r.dictionary {
            self.dictionary_panel(page, cx)
        } else {
            let editor = self.editor.read(cx);
            let target = editor.spelling_target(cx);
            let current = target.is_some() && target == r.target;
            let active = match &r.stage {
                Stage::Suggest(a) => current && a.issue.range == editor.position().range(),
                Stage::Loading(_) => target.is_none(),
                _ => current,
            };
            let stage = match &r.stage {
                Stage::Checking {
                    position, count, ..
                } if active => {
                    let text = if r.scope == ReviewScope::Manuscript {
                        format!(
                            "Revisando el manuscrito… {} %",
                            number(100 * (position - 1) / count.max(&1))
                        )
                    } else {
                        "Revisando esta escena…".to_owned()
                    };
                    div()
                        .id("checking")
                        .test_support()
                        .role(Role::Label)
                        .aria_label(text.clone())
                        .text_sm()
                        .text_color(t.muted_foreground)
                        .child(text)
                        .into_any_element()
                }
                Stage::Failed(problem) => v_flex()
                    .gap_2()
                    .flex_none()
                    .child(
                        div()
                            .text_sm()
                            .text_color(t.danger)
                            .child("No se completó la revisión."),
                    )
                    .child(div().text_size(tiny()).child(problem.clone()))
                    .child(
                        Button::new("retry-review")
                            .outline()
                            .label("Reintentar")
                            .on_click(cx.listener(|s, _, w, cx| s.review_step(true, w, cx))),
                    )
                    .into_any_element(),
                Stage::Loading(_) if active => {
                    message("reading", "Abriendo la escena…", cx).into_any_element()
                }
                Stage::Clean if active => v_flex()
                    .flex_none()
                    .gap_2()
                    .py_2()
                    .child(icon("check-check").size_6().text_color(t.primary))
                    .child(
                        div()
                            .font_family(theme::PROSE)
                            .text_xl()
                            .child("Revisión completa"),
                    )
                    .child(message(
                        "review-done",
                        if r.scope == ReviewScope::Manuscript {
                            "Sin avisos pendientes en el manuscrito."
                        } else {
                            "Sin avisos en esta escena."
                        },
                        cx,
                    ))
                    .into_any_element(),
                Stage::Suggest(a) if active => self.suggestions_panel(a, r, compact, cx),
                _ => v_flex()
                    .flex_none()
                    .gap_3()
                    .child(message("review-paused", "Revisión en pausa.", cx))
                    .child(
                        Button::new("restart-review")
                            .outline()
                            .label("Revisar desde el cursor")
                            .on_click(cx.listener(|s, _, w, cx| s.review_step(true, w, cx))),
                    )
                    .into_any_element(),
            };
            v_flex()
                .w_full()
                .flex_none()
                .gap_3()
                .when(!compact, |v| v.child(self.review_controls(r, book, cx)))
                .child(stage)
                .when_some(
                    r.undo.filter(|edit| edit.target.matches_text(book)),
                    |v, edit| v.child(self.review_undo_button(edit, cx)),
                )
                .child(divider(cx))
                .child(self.spelling_settings(count, cx))
                .into_any_element()
        };
        v_flex()
            .id("proofreading")
            .test_support()
            .track_focus(&r.focus)
            .on_key_down(cx.listener(Self::review_key))
            .size_full()
            .flex_none()
            .bg(t.sidebar.opacity(0.63))
            .border_l_1()
            .border_color(t.border)
            .child(header)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        v_flex()
                            .id("review-scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&r.scroll)
                            .child(
                                v_flex()
                                    .w_full()
                                    .flex_none()
                                    .p_4()
                                    .pt_3()
                                    .when(compact, |v| v.p_2())
                                    .child(body),
                            ),
                    )
                    .vertical_scrollbar(&r.scroll),
            )
            .into_any_element()
    }
}

impl Studio {
    fn suggestions_panel(
        &self,
        a: &Advice,
        r: &Review,
        compact: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let t = cx.theme();
        let doc = self.book.read(cx).current().expect("current review").body();
        let spelling = a.issue.finding == Finding::Spelling;
        let label = if spelling {
            "Palabra desconocida"
        } else {
            "Palabra repetida"
        };
        let context = v_flex()
            .flex_none()
            .w_full()
            .gap_2()
            .rounded_lg()
            .bg(t.background)
            .border_1()
            .border_color(t.border)
            .p_3()
            .when(compact, |v| v.py_1p5().px_2().gap_0p5())
            .child(
                div()
                    .id("issue-word")
                    .role(Role::Label)
                    .test_support()
                    .aria_label(format!("{label} · {}", a.word))
                    .text_size(tiny())
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.muted_foreground)
                    .child(label),
            )
            .child(
                div()
                    .text_base()
                    .font_family(theme::PROSE)
                    .overflow_hidden()
                    .line_clamp(if compact { 2 } else { 5 })
                    .child(excerpt(doc, a, compact, cx)),
            );
        let mut options = v_flex().flex_none().gap_1();
        for index in 0..a.options.len() {
            let label = a.choice(index).to_owned();
            let active = index == r.choice;
            options = options.child(
                Button::new(("suggestion", index))
                    .w_full()
                    .when(active, |b| b.primary())
                    .when(!active, |b| b.ghost())
                    .accessibility_label(if spelling {
                        format!("Cambiar por {label}")
                    } else {
                        label.clone()
                    })
                    .tooltip(if spelling {
                        format!("Cambiar «{}» por «{label}»", a.word)
                    } else {
                        "Eliminar la segunda aparición".into()
                    })
                    .child(
                        h_flex()
                            .w_full()
                            .min_w_0()
                            .gap_2()
                            .child(div().flex_1().min_w_0().truncate().child(label))
                            .when(active, |v| v.child(icon("corner-down-left").size_3p5())),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| s.review_apply(index, w, cx))),
            );
        }
        v_flex()
            .gap_3()
            .flex_none()
            .when(compact, |v| v.gap_2())
            .child(context)
            .when(r.wrapped && !compact, |v| {
                v.child(
                    div()
                        .text_size(tiny())
                        .text_color(t.muted_foreground)
                        .child("Has vuelto al inicio de la revisión."),
                )
            })
            .when(spelling && (!compact || a.options.is_empty()), |v| {
                v.child(
                    div()
                        .text_size(tiny())
                        .text_color(t.muted_foreground)
                        .child(if a.options.is_empty() {
                            "Sin sugerencias"
                        } else {
                            "Cambiar por"
                        }),
                )
            })
            .when(!a.options.is_empty(), |v| v.child(options))
            .when(!spelling, |v| {
                v.child(
                    Button::new("omit-issue")
                        .outline()
                        .label("Conservar repetición")
                        .tooltip("Omitir solo esta repetición durante la sesión")
                        .on_click(cx.listener(|s, _, w, cx| s.review_omit(w, cx))),
                )
            })
            .when(spelling, |v| {
                v.child(
                    v_flex()
                        .gap_1()
                        .flex_none()
                        .child(
                            Button::new("learn-word")
                                .outline()
                                .icon(icon("book-plus"))
                                .label("Añadir al diccionario")
                                .tooltip("Guardar esta palabra solo en esta historia")
                                .on_click(cx.listener(|s, _, w, cx| s.review_word(true, w, cx))),
                        )
                        .child(
                            h_flex()
                                .flex_none()
                                .justify_between()
                                .child(
                                    Button::new("omit-issue")
                                        .ghost()
                                        .small()
                                        .label("Omitir")
                                        .tooltip("Omitir esta aparición durante la sesión")
                                        .on_click(cx.listener(|s, _, w, cx| s.review_omit(w, cx))),
                                )
                                .child(
                                    Button::new("ignore-word")
                                        .ghost()
                                        .small()
                                        .label("Ignorar todas")
                                        .tooltip("Ignorar esta palabra durante la sesión")
                                        .on_click(
                                            cx.listener(|s, _, w, cx| s.review_word(false, w, cx)),
                                        ),
                                ),
                        ),
                )
            })
            .into_any_element()
    }

    fn open_dictionary(&mut self, page: usize, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(review) = &mut self.review {
            review.stage = Stage::Paused;
            review.dictionary = Some(page);
            review.scroll = ScrollHandle::new();
            review.focus.focus(w, cx);
            cx.notify();
        }
    }

    fn add_dictionary_word(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let owner = cx.weak_entity();
        let story = self.book.clone();
        forms::prompt(
            w,
            cx,
            "Añadir al diccionario",
            "Una palabra de hasta 64 letras, solo para esta historia.",
            String::new(),
            "Añadir",
            move |word, w, cx| {
                owner
                    .update(cx, |s, cx| {
                        if story != s.book || s.editor.read(cx).read_only(cx) {
                            return Err(Failure::Message(
                                "La historia ya no está disponible.".into(),
                            ));
                        }
                        if !story.update(cx, |b, _| b.learn_word(word))? {
                            return Err(Failure::Message(
                                "La palabra ya está en este diccionario.".into(),
                            ));
                        }
                        s.changed(w, cx);
                        let vocabulary = story.read(cx).project().vocabulary();
                        let key = lunita_domain::normalized(word.trim()).to_lowercase();
                        let index = vocabulary
                            .words()
                            .position(|s| s.to_lowercase() == key)
                            .unwrap_or(0);
                        s.open_dictionary(index / WORDS_PER_PAGE, w, cx);
                        Ok(())
                    })
                    .map_err(|_| Failure::Disconnected)?
            },
        );
    }

    fn dictionary_panel(&self, requested: usize, cx: &Context<Self>) -> AnyElement {
        let t = cx.theme();
        let book = self.book.read(cx);
        let words = book.project().vocabulary().words();
        let pages = words.len().div_ceil(WORDS_PER_PAGE);
        let page = requested.min(pages.saturating_sub(1));
        let ignored = book.ignored_count();
        let mut list=v_flex().flex_none().gap_3()
            .child(h_flex().flex_none().gap_1()
                .child(tool("back-to-review","chevron-left","Volver a la revisión")
                    .small().on_click(cx.listener(|s,_,w,cx|s.review_step(true,w,cx))))
                .child(div().flex_1().min_w_0().text_sm().font_weight(FontWeight::SEMIBOLD).child("Diccionario"))
                .child(div().text_size(tiny()).text_color(t.muted_foreground).child(number(words.len()))))
            .child(div().text_size(tiny()).text_color(t.muted_foreground)
                .child("Los nombres y términos de esta lista se guardan en el archivo .lun de esta historia."))
            .child(Button::new("dictionary-add").outline().icon(icon("plus")).label("Añadir palabra")
                .on_click(cx.listener(|s,_,w,cx|s.add_dictionary_word(w,cx))))
            .when(ignored>0,|v|v.child(Button::new("clear-ignored").small().ghost()
                .label(format!("Revisar omisiones · {}",number(ignored)))
                .on_click(cx.listener(|s,_,w,cx|{
                    s.book.update(cx, |b,_|b.reset_ignored());
                    s.review_step(true,w,cx);
                }))))
            .child(divider(cx))
            .when(pages==0,|v|v.child(message("dictionary-empty","Aún no hay palabras guardadas.",cx)))
            .when(pages>1,|v|v.child(h_flex().flex_none().justify_between()
                .child(tool("word-prev","chevron-left","Página anterior").small().disabled(page==0)
                    .on_click(cx.listener(move|s,_,w,cx|s.open_dictionary(page.saturating_sub(1),w,cx))))
                .child(div().text_size(tiny()).child(format!("{} de {}",number(page+1),number(pages))))
                .child(tool("word-next","chevron-right","Página siguiente").small().disabled(page+1>=pages)
                    .on_click(cx.listener(move|s,_,w,cx|s.open_dictionary(page+1,w,cx))))));
        let mut rows = v_flex().flex_none().gap_1();
        for (index, word) in words
            .enumerate()
            .skip(page * WORDS_PER_PAGE)
            .take(WORDS_PER_PAGE)
        {
            let word = word.to_owned();
            rows = rows.child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(theme::PROSE)
                            .text_base()
                            .child(word.clone()),
                    )
                    .child(
                        tool(("forget-word", index), "x", format!("Olvidar {word}"))
                            .small()
                            .on_click(cx.listener(move |s, _, w, cx| {
                                if !s.editor.read(cx).read_only(cx)
                                    && s.book.update(cx, |b, _| b.forget_word(&word))
                                {
                                    s.changed(w, cx);
                                    s.open_dictionary(page, w, cx);
                                }
                            })),
                    ),
            );
        }
        list = list.child(rows);
        list.into_any_element()
    }
}

const WORDS_PER_PAGE: usize = 12;
