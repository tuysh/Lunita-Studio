use super::*;
use gpui_kit::{
    FontWeight, HighlightStyle, Role, StyledText, TestSupportExt as _,
    component::{
        ActiveTheme, Disableable, Selectable, Sizable,
        button::{Button, ButtonVariants},
        h_flex,
        input::{Input, MoveDown, MoveUp},
        v_flex,
    },
    div, rems, uniform_list,
};

impl Finder {
    fn scopes(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut row = h_flex().gap_1();
        for (scope, label) in [
            (Scope::Project, "Proyecto"),
            (Scope::Scene, "Escena"),
            (Scope::Replace, "Reemplazar"),
        ] {
            row = row.child(
                Button::new(label)
                    .small()
                    .ghost()
                    .selected(self.scope == scope)
                    .aria_selected(self.scope == scope)
                    .when(compact && scope == Scope::Project, |b| {
                        b.icon(icon("library-big"))
                            .tooltip(label)
                            .accessibility_label(label)
                    })
                    .when(!compact || scope != Scope::Project, |b| b.label(label))
                    .disabled(self.replacing)
                    .on_click(cx.listener(move |s, _, w, cx| {
                        if s.scope != scope {
                            s.scope = scope;
                            s.refresh(cx);
                        }
                        s.term.update(cx, |f, cx| f.focus(w, cx));
                    })),
            );
        }
        row
    }

    fn filters(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let toggle = |id: &'static str,
                      label: Option<&'static str>,
                      tooltip: &'static str,
                      field: fn(&mut SearchOptions) -> &mut bool| {
            let mut options = self.options;
            let pressed = *field(&mut options);
            Button::new(id)
                .small()
                .ghost()
                .selected(pressed)
                .toggled(pressed)
                .when(label.is_none(), |b| b.icon(icon(id)))
                .when_some(label, |b, label| b.label(label))
                .accessibility_label(tooltip)
                .tooltip(tooltip)
                .disabled(self.replacing)
                .on_click(cx.listener(move |s, _, w, cx| {
                    let flag = field(&mut s.options);
                    *flag = !*flag;
                    s.refresh(cx);
                    s.term.update(cx, |f, cx| f.focus(w, cx));
                }))
        };
        h_flex()
            .gap_1()
            .child(toggle(
                "match-case",
                Some("Aa"),
                "Distinguir mayúsculas y minúsculas",
                |o| &mut o.case_sensitive,
            ))
            .child(toggle(
                "whole-word",
                (!compact).then_some("Palabra completa"),
                "Buscar solo palabras completas",
                |o| &mut o.whole_word,
            ))
            .child(toggle("regex", None, "Usar expresiones regulares", |o| {
                &mut o.regex
            }))
    }

    fn actions(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let disabled = self.count() == 0 || self.replacing || self.locked(cx);
        h_flex()
            .gap_2()
            .w_full()
            .when(self.undo.is_some(), |row| {
                row.child(
                    tool("replace-undo", "undo-2", "Deshacer el último reemplazo")
                        .when(!compact, |button| button.label("Deshacer"))
                        .when(compact, |b| b.small())
                        .disabled(self.replacing || self.locked(cx))
                        .on_click(cx.listener(|s, _, w, cx| s.undo(w, cx))),
                )
            })
            .child(div().flex_1())
            .child(
                Button::new("replace-all")
                    .when(compact, |b| b.small())
                    .outline()
                    .label("Reemplazar todo")
                    .tooltip("Reemplazar las coincidencias pendientes en esta escena")
                    .disabled(disabled)
                    .on_click(cx.listener(|s, _, w, cx| s.replace(true, w, cx))),
            )
            .child(
                Button::new("replace")
                    .when(compact, |b| b.small())
                    .primary()
                    .label("Reemplazar")
                    .tooltip("Reemplazar y pasar a la siguiente · Ctrl+Intro")
                    .disabled(disabled)
                    .on_click(cx.listener(|s, _, w, cx| s.replace(false, w, cx))),
            )
    }

    fn status(&self, cx: &Context<Self>) -> String {
        if self.replacing {
            return "Reemplazando…".into();
        }
        if self.waiting {
            return "Buscando…".into();
        }
        let n = match &self.results {
            Results::Project(hits) => hits.len(),
            Results::Scene(scene) => scene.pass.remaining(),
        };
        if n == 0 {
            return String::new();
        }
        let extra = if self.scope == Scope::Project && n == 100 {
            "+"
        } else {
            ""
        };
        let suffix = if self.scope == Scope::Replace && self.locked(cx) {
            " · Solo lectura"
        } else {
            ""
        };
        format!(
            "{} de {}{extra}{suffix}",
            number(self.active + 1),
            number(n)
        )
    }

    fn empty(&self, cx: &Context<Self>) -> String {
        if self.waiting || self.issue.is_some() {
            return String::new();
        }
        if let Results::Scene(scene) = &self.results
            && scene.handled > 0
        {
            return "No quedan coincidencias en esta búsqueda.".into();
        }
        if self.term.read(cx).value().is_empty() {
            return "Escribe una palabra o una frase.".into();
        }
        if self.options.regex {
            return "Sin coincidencias. La expresión debe encontrar texto no vacío.".into();
        }
        "Sin coincidencias".into()
    }

    fn rows(&self, short: bool, cx: &Context<Self>) -> impl IntoElement + use<> {
        let owner = cx.entity();
        uniform_list("results", self.count(), move |range, w, cx| {
            let narrow = content_size(w).width < w.rem_size() * 32.;
            let s = owner.read(cx);
            let book = s.book.read(cx);
            let t = cx.theme();
            range
                .filter_map(|ix| {
                    let mut hit = s.hit(ix)?;
                    if narrow
                        && let Some(mark) = &mut hit.highlight
                        && let Some((at, _)) = hit.preview[..mark.start].char_indices().rev().nth(8)
                    {
                        // Preserve the actual occurrence before ellipsizing
                        // the far edge of a narrow or high-DPI window.
                        hit.preview.replace_range(..at, "…");
                        *mark = (mark.start - at + "…".len())..(mark.end - at + "…".len());
                    }
                    let node = book.project().node(hit.id)?;
                    let weak = owner.downgrade();
                    let active = ix == s.active;
                    let excerpt = if hit.highlight.is_none() && hit.preview.trim().is_empty() {
                        format!(
                            "{} · {}",
                            node.details.status.label(),
                            word_label(node.words)
                        )
                    } else {
                        hit.preview
                    };
                    let label = format!("{} · {excerpt}", node.title);
                    let mark = HighlightStyle {
                        color: Some(t.foreground),
                        background_color: Some(crate::theme::marker(cx)),
                        font_weight: Some(FontWeight::SEMIBOLD),
                        ..Default::default()
                    };
                    let snippet = StyledText::new(excerpt)
                        .with_highlights(hit.highlight.into_iter().map(|bytes| (bytes, mark)));
                    let row = h_flex()
                        .id(("result", ix))
                        .w_full()
                        .px_3()
                        .gap_3()
                        .role(Role::ListBoxOption)
                        .aria_selected(active)
                        .aria_label(label)
                        .test_support()
                        .cursor_pointer()
                        .rounded_md()
                        .when(active, |e| e.bg(t.sidebar_accent))
                        .when(!active, |e| e.hover(|e| e.bg(t.list_hover)));
                    let row = if s.scope == Scope::Project {
                        row.h_16()
                            .child(
                                icon(if node.is_folder() {
                                    "folder"
                                } else {
                                    "file-text"
                                })
                                .text_color(t.muted_foreground),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(node.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(tiny())
                                            .text_color(t.muted_foreground)
                                            .child(snippet),
                                    ),
                            )
                    } else {
                        row.h(rems(if short { 2.0 } else { 2.5 }))
                            .child(
                                div()
                                    .w_6()
                                    .text_size(tiny())
                                    .text_right()
                                    .text_color(if active {
                                        t.primary
                                    } else {
                                        t.muted_foreground
                                    })
                                    .child(scene_number(ix + 1)),
                            )
                            .child(div().flex_1().min_w_0().truncate().text_sm().child(snippet))
                    };
                    Some(
                        row.when(active && s.scope != Scope::Replace, |row| {
                            row.child(icon("corner-down-left").text_color(t.primary))
                        })
                        .on_click(move |_, w, cx| {
                            _ = weak.update(cx, |s, cx| {
                                if s.replacing {
                                    return;
                                }
                                s.select(ix, cx);
                                if s.scope == Scope::Replace {
                                    s.replacement.update(cx, |f, cx| f.focus(w, cx));
                                } else if s.open(w) {
                                    w.close_dialog(cx);
                                }
                            });
                        }),
                    )
                })
                .collect::<Vec<_>>()
        })
        .track_scroll(&self.scroll)
        .size_full()
    }
}

impl Render for Finder {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let area = content_size(w);
        let compact = area.width / w.rem_size() < 32.;
        let short = area.height / w.rem_size() < 23.;
        let project = self.scope == Scope::Project;
        let replace = self.scope == Scope::Replace;
        let item = if project {
            4.
        } else if short {
            2.
        } else {
            2.5
        };
        let chrome = match (short, replace) {
            (true, true) => 13.,
            (true, false) => 10.,
            (false, true) => 19.,
            (false, false) => 15.,
        };
        let height = (area.height / w.rem_size() - chrome).clamp(item, item * 5.);
        let book = self.book.read(cx);
        let title = if project {
            "En todo el proyecto".to_owned()
        } else {
            book.project()
                .node(book.selected())
                .map(|n| n.title.clone())
                .unwrap_or_default()
        };
        let scopes = self.scopes(compact, cx);
        let filters = self.filters(compact, cx);
        let muted = cx.theme().muted_foreground;
        let status = self.status(cx);
        v_flex()
            .w_full()
            .gap_2()
            .when(short, |col| col.gap_1())
            .capture_action(cx.listener(|s, _: &MoveUp, _, cx| s.step(false, cx)))
            .capture_action(cx.listener(|s, _: &MoveDown, _, cx| s.step(true, cx)))
            .capture_action(cx.listener(Self::enter))
            .when(compact, |col| col.items_start())
            .child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .gap_1()
                    .flex_wrap()
                    .child(scopes)
                    .child(filters),
            )
            .child(
                Input::new(&self.term)
                    .when(short, |f| f.small())
                    .prefix(icon("search"))
                    .aria_label("Buscar")
                    .cleanable(true)
                    .disabled(self.replacing),
            )
            .when(replace, |col| {
                col.child(
                    Input::new(&self.replacement)
                        .when(short, |f| f.small())
                        .prefix(icon("replace"))
                        .aria_label("Sustituir por")
                        .disabled(self.replacing),
                )
            })
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .text_size(tiny())
                    .text_color(muted)
                    .child(div().flex_1().min_w_0().truncate().child(title))
                    .child(
                        div()
                            .id("find-status")
                            .role(Role::Label)
                            .test_support()
                            .aria_label(status.clone())
                            .child(status),
                    ),
            )
            .when_some(self.issue.clone(), |col, reason| {
                col.child(
                    div()
                        .id("find-error")
                        .role(Role::Label)
                        .test_support()
                        .aria_label(reason.clone())
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(reason),
                )
            })
            .child(
                div()
                    .w_full()
                    .h(rems(height))
                    .flex_none()
                    .when(self.count() > 0, |list| list.child(self.rows(short, cx)))
                    .when(self.count() == 0, |list| {
                        list.flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .text_color(muted)
                            .child(self.empty(cx))
                    }),
            )
            .when(replace, |col| col.child(self.actions(compact, cx)))
            .when(!compact && !short, |col| {
                col.child(div().text_size(tiny()).text_color(muted).child(
                    if self.options.regex && replace {
                        "Grupos con $1 o ${nombre}     $$ para escribir $     Esc  Cerrar"
                    } else if replace {
                        "↑ ↓  Seleccionar     Ctrl+Intro  Reemplazar     Esc  Cerrar"
                    } else {
                        "↑ ↓  Seleccionar     Intro  Abrir     Esc  Cerrar"
                    },
                ))
            })
    }
}
