//! The inspector dock also serves as a drawer in a small window.
use super::{
    super::{PreviousIssue, ReviewSpelling},
    *,
};
use crate::{theme, widgets::*};
use gpui_kit::{
    AnyElement, FontWeight, HighlightStyle, Role, StyledText, TestSupportExt as _,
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
};
use lunita_application::Workspace;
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

pub(super) fn divider(cx: &App) -> impl IntoElement {
    div().h_px().flex_none().bg(cx.theme().border).w_full()
}

pub(super) fn message(id: &'static str, label: &'static str, cx: &App) -> impl IntoElement {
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
                tool("review-prev", "chevron-left", self.tip(PreviousIssue))
                    .small()
                    .disabled(target.is_none())
                    .on_click(cx.listener(|s, _, w, cx| s.review_step(false, w, cx))),
            )
            .child(
                tool("review-next", "chevron-right", self.tip(ReviewSpelling))
                    .small()
                    .disabled(target.is_none())
                    .on_click(cx.listener(|s, _, w, cx| s.review_step(true, w, cx))),
            )
    }

    pub(in crate::studio) fn review_panel(
        &self,
        r: &Review,
        w: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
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
        let body = if let Some(page) = &r.dictionary {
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
}
