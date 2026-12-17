//! Optional, single-scene spelling review. The inspector's layout and the
//! writer's choice of live underlines survive opening and closing this panel.
use super::{Mode, Studio, forms};
use crate::{
    editor::{Advice, Command, Target},
    theme,
    widgets::*,
};
use gpui_kit::{
    AnyElement, App, FocusHandle, FontWeight, HighlightStyle, KeyDownEvent, Role, StyledText, Task,
    TestSupportExt as _, Window,
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
        checkbox::Checkbox,
        h_flex,
        scroll::ScrollableElement as _,
        v_flex,
    },
    div,
    prelude::*,
};
use lunita_application::{Failure, Finding};
use lunita_domain::{Document, Selection};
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
    Checking { _job: Job },
    Suggest(Advice),
    Clean,
    Paused,
}

pub(super) struct Review {
    focus: FocusHandle,
    target: Option<Target>,
    stage: Stage,
    dictionary: Option<usize>,
    choice: usize,
    undo: Option<Target>,
    wrapped: bool,
}

impl Studio {
    pub(super) fn close_review(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.review = None;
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
            matches!(&r.stage, Stage::Suggest(a) if Some(a.target) == target && a.issue.range == selection.range())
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
            target: None,
            stage: Stage::Paused,
            dictionary: None,
            choice: 0,
            undo: None,
            wrapped: false,
        });
        review.dictionary = None;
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
        let doc = book.draft(target.id).expect("loaded target").body().clone();
        let reader = book.proofreader(&editor.speller);
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&cancel);
        let job = cx.spawn_in(w, async move |this, cx| {
            let advice = cx
                .background_spawn(async move {
                    let stopped = || flag.load(Ordering::Relaxed);
                    let here = if include { reader.at(&doc, from) } else { None };
                    let issue = here.or_else(|| reader.seek(&doc, from, forward, stopped))?;
                    if stopped() {
                        return None;
                    }
                    Some(Advice::prepare(target, &doc, &reader, issue))
                })
                .await;
            _ = this.update_in(cx, |s, w, cx| {
                let Some(review) = &mut s.review else { return };
                if review.target != Some(target) || !matches!(review.stage, Stage::Checking { .. })
                {
                    return;
                }
                let editor = s.editor.read(cx);
                // Finishing a background search must never move a writer's new
                // insertion point, change focus or edit a different revision.
                review.stage = if editor.spelling_target(cx) != Some(target)
                    || editor.position() != position
                    || !review.focus.contains_focused(w, cx)
                {
                    Stage::Paused
                } else if let Some(a) = advice {
                    let range = &a.issue.range;
                    review.wrapped = !include
                        && if forward {
                            range.start < from
                        } else {
                            range.start >= from
                        };
                    s.editor.update(cx, |e, cx| {
                        e.select(
                            Selection {
                                anchor: range.start,
                                head: range.end,
                            },
                            w,
                            cx,
                        )
                    });
                    Stage::Suggest(a)
                } else {
                    Stage::Clean
                };
                cx.notify();
            });
        });
        review.stage = Stage::Checking {
            _job: Job { cancel, _task: job },
        };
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
        if self.editor.update(cx, |e, cx| a.apply(index, e, w, cx)) {
            r.undo = self.editor.read(cx).spelling_target(cx);
            let from = a.issue.edit_range().start + a.options[index].chars().count();
            self.seek_review(from, true, false, w, cx);
        }
    }

    fn review_omit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(Review {
            stage: Stage::Suggest(a),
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
                .update(cx, |e, cx| e.ignore_once(a.target, &a.issue, cx))
        {
            self.editor
                .update(cx, |e, cx| e.select(Selection::caret(end), w, cx));
            self.seek_review(end, true, false, w, cx);
        }
    }

    fn review_word(&mut self, remember: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(Review {
            stage: Stage::Suggest(advice),
            dictionary: None,
            ..
        }) = &self.review
        else {
            return;
        };
        let editor = self.editor.read(cx);
        if advice.issue.finding != Finding::Spelling
            || editor.spelling_target(cx) != Some(advice.target)
            || editor.position().range() != advice.issue.range
        {
            return;
        }
        let from = advice.issue.range.end;
        let word = advice.word.clone();
        let previous = advice.target;
        self.word(&word, remember, w, cx);
        if self.editor.read(cx).spelling_target(cx) != Some(previous) {
            self.editor
                .update(cx, |e, cx| e.select(Selection::caret(from), w, cx));
            self.seek_review(from, true, false, w, cx);
        }
    }

    fn review_history(&mut self, command: Command, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(review) = &mut self.review {
            review.undo = None;
            self.editor.update(cx, |e, cx| e.command(command, w, cx));
            self.seek_review(
                self.editor.read(cx).position().range().start,
                true,
                true,
                w,
                cx,
            );
        }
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
                    cx.notify();
                }
            }
            (false, false, "left" | "right") => self.review_step(e.keystroke.key == "right", w, cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}

fn excerpt(doc: &Document, a: &Advice, cx: &App) -> StyledText {
    let area = &a.issue.range;
    let before = doc.slice(area.start.saturating_sub(35)..area.start);
    let after = doc.slice(area.end..(area.end + 35).min(doc.len()));
    let left = before.rsplit('\n').next().unwrap_or_default().trim_start();
    let right = after.split('\n').next().unwrap_or_default().trim_end();
    let mut text = String::new();
    if area.start > 35 && !before.contains('\n') {
        text.push('…');
        text.push_str(left.split_once(' ').map_or(left, |(_, s)| s));
    } else {
        text.push_str(left);
    }
    let start = text.len();
    text.push_str(&a.word);
    let end = text.len();
    if area.end + 35 < doc.len() && !after.contains('\n') {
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
    pub(super) fn review_panel(&self, r: &Review, cx: &Context<Self>) -> AnyElement {
        let t = cx.theme();
        let book = self.book.read(cx);
        let count = book.project().vocabulary().words().len();
        let header = h_flex()
            .h_12()
            .pl_4()
            .pr_2()
            .gap_2()
            .flex_none()
            .border_b_1()
            .border_color(t.border)
            .child(icon("spell-check").text_color(t.primary))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Ortografía"),
            )
            .child(div().flex_1())
            .child(
                tool("close-review", "x", "Cerrar revisión · Esc")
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
            let controls = h_flex()
                .w_full()
                .flex_none()
                .gap_1()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(tiny())
                        .text_color(t.muted_foreground)
                        .child("Español · Escena"),
                )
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
                );
            let stage = match &r.stage {
                Stage::Checking { .. } if active => {
                    message("checking", "Revisando esta escena…", cx).into_any_element()
                }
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
                    .child(message("review-done", "Sin avisos en esta escena.", cx))
                    .into_any_element(),
                Stage::Suggest(a) if active => self.suggestions_panel(a, r, cx),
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
            v_flex().w_full().flex_none().gap_3()
                .child(controls)
                .child(stage)
                .when(r.undo.is_some() && r.undo==target, |v| v.child(
                    Button::new("review-undo").small().ghost().icon(icon("undo-2")).label("Deshacer corrección")
                    .tooltip("Deshacer corrección · Ctrl+Z")
                    .on_click(cx.listener(|s,_,w,cx|s.review_history(Command::Undo,w,cx)))
                ))
                .child(divider(cx))
                .child(v_flex().gap_3().flex_none().py_1()
                    .child(Checkbox::new("live-spelling").label("Subrayar al escribir").checked(self.prefs.spelling)
                        .on_change(cx.listener(|s,v:&bool,_,cx|s.preference(cx,|p|p.spelling = *v))))
                    .child(Checkbox::new("automatic-spelling").label("Autocorregir al escribir").checked(self.prefs.autocorrect)
                        .on_change(cx.listener(|s,v:&bool,_,cx|s.preference(cx,|p|p.autocorrect = *v))))
                    .child(div().text_size(tiny()).text_color(t.muted_foreground)
                        .child("Corrige erratas frecuentes al pulsar espacio o Intro. Ctrl+Z deshace el cambio.")))
                .child(divider(cx))
                .child(Button::new("review-dictionary").ghost()
                    .icon(icon("book-open-text")).label(format!("Diccionario · {}",number(count)))
                    .tooltip("Diccionario de esta historia")
                    .on_click(cx.listener(|s,_,w,cx|s.open_dictionary(0,w,cx))))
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
                v_flex()
                    .id(if r.dictionary.is_none() {
                        "review-scroll"
                    } else {
                        "words-scroll"
                    })
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .p_4()
                    .pt_3()
                    .child(body)
                    .overflow_y_scrollbar(),
            )
            .into_any_element()
    }
}

impl Studio {
    fn suggestions_panel(&self, a: &Advice, r: &Review, cx: &Context<Self>) -> AnyElement {
        let t = cx.theme();
        let doc = self
            .book
            .read(cx)
            .draft(a.target.id)
            .expect("current review")
            .body();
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
                    .line_clamp(5)
                    .child(excerpt(doc, a, cx)),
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
            .child(context)
            .when(r.wrapped, |v| {
                v.child(
                    div()
                        .text_size(tiny())
                        .text_color(t.muted_foreground)
                        .child("Has vuelto al inicio de la revisión."),
                )
            })
            .when(spelling, |v| {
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
