//! Scene details, independent disclosure controls and the pinned word goal.
use super::{Field, Studio};
use crate::{studio::binder::meter, widgets::*};
use gpui_kit::{
    AnyElement, App, Div, Entity, FontWeight, Role, TestSupportExt as _, Window,
    component::{
        ActiveTheme, Sizable,
        button::{Button, ButtonVariants},
        h_flex,
        input::{Textarea, TextareaState},
        scroll::ScrollableElement as _,
        switch::Switch,
        v_flex,
    },
    div,
    prelude::*,
    rems,
};
use lunita_domain::Id;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum TextField {
    Summary,
    Notes,
}

impl Studio {
    fn scene_header(&self, cx: &Context<Self>) -> Div {
        let book = self.book.read(cx);
        let id = book.selected();
        let node = book.project().node(id).unwrap();
        let export = book.project().root(id) == Some(Id::MANUSCRIPT);
        let open = self.inspector.export_open;
        let label = if node.details.label.is_empty() {
            "Etiqueta"
        } else {
            &node.details.label
        };
        let t = cx.theme();
        v_flex()
            .flex_none()
            .pt_4()
            .pb_3()
            .gap_1()
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .id("inspector-title")
                    .role(Role::Label)
                    .aria_label(format!("Documento activo · {}", node.title))
                    .test_support()
                    .text_size(rems(1.18))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_clamp(2)
                    .text_ellipsis()
                    .child(node.title.clone()),
            )
            .child(
                h_flex()
                    .gap_2()
                    .w_full()
                    .child(self.status_menu(id, cx))
                    .child(div().h_3().w_px().bg(t.input).flex_none())
                    .child(
                        Button::new("tag")
                            .ghost()
                            .small()
                            .px_0()
                            .flex_1()
                            .min_w_0()
                            .accessibility_label(format!("Cambiar etiqueta · {label}"))
                            .tooltip(format!("Cambiar etiqueta · {label}"))
                            .child(
                                h_flex()
                                    .w_full()
                                    .min_w_0()
                                    .gap_1p5()
                                    .text_size(rems(0.84))
                                    .text_color(t.muted_foreground)
                                    .child(icon("tag").size_3p5().flex_none())
                                    .child(div().min_w_0().truncate().child(label.to_owned())),
                            )
                            .on_click(
                                cx.listener(move |s, _, w, cx| s.prompt(Field::Tag(id), w, cx)),
                            ),
                    )
                    .when(export, |v| {
                        v.child(
                            tool(
                                "inspector-export",
                                if open {
                                    "chevron-down"
                                } else {
                                    "chevron-right"
                                },
                                if node.details.compile {
                                    "Opciones de exportación"
                                } else {
                                    "Excluido al exportar"
                                },
                            )
                            .small()
                            .aria_expanded(open)
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.inspector.export_open = !s.inspector.export_open;
                                cx.notify();
                            })),
                        )
                    }),
            )
            .when(export && open, |v| {
                v.child(
                    Switch::new("include")
                        .label("Incluir al exportar")
                        .checked(node.details.compile)
                        .on_change(cx.listener(move |s, value: &bool, w, cx| {
                            s.update_details(id, w, cx, |d| d.compile = *value)
                        })),
                )
            })
    }

    fn text_section(&self, field: TextField, cx: &Context<Self>) -> Div {
        let inspector = &self.inspector;
        let (id, title, input, open) = match field {
            TextField::Summary => (
                "synopsis",
                "Sinopsis",
                &inspector.summary,
                inspector.summary_open,
            ),
            TextField::Notes => ("notes", "Notas", &inspector.notes, inspector.notes_open),
        };
        let large = inspector.enlarged == Some(field);
        let t = cx.theme();
        let head = h_flex()
            .w_full()
            .flex_none()
            .child(
                Button::new(id)
                    .ghost()
                    .px_0()
                    .flex_1()
                    .min_w_0()
                    .accessibility_label(title)
                    .aria_expanded(open)
                    .child(section_title(title, open))
                    .on_click(cx.listener(move |s, _, w, cx| {
                        let inspector = &mut s.inspector;
                        inspector.enlarged = None;
                        match field {
                            TextField::Summary => inspector.summary_open = !open,
                            TextField::Notes => inspector.notes_open = !open,
                        }
                        if open {
                            s.focus_content(w, cx);
                        }
                        cx.notify();
                    })),
            )
            .when(open, |v| {
                v.child(
                    tool(
                        ("enlarge-section", field as usize),
                        if large { "minimize-2" } else { "maximize-2" },
                        format!(
                            "{} {}",
                            if large { "Reducir" } else { "Ampliar" },
                            title.to_lowercase()
                        ),
                    )
                    .small()
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.inspector.enlarged = (!large).then_some(field);
                        let input = match field {
                            TextField::Summary => &s.inspector.summary,
                            TextField::Notes => &s.inspector.notes,
                        };
                        input.update(cx, |f, cx| f.focus(w, cx));
                        cx.notify();
                    })),
                )
            });
        let mut section = v_flex()
            .w_full()
            .py_3()
            .gap_1p5()
            .when(large, |v| v.flex_1().min_h_0())
            .when(!large, |v| {
                v.flex_none().border_b_1().border_color(t.border)
            })
            .child(head);
        if open {
            section = section.child(text_area(input, title, large, cx));
        } else {
            let value = input.read(cx).value();
            let preview = value.chars().take(100).collect::<String>();
            let line = preview
                .lines()
                .find(|line| !line.trim().is_empty())
                .unwrap_or(if field == TextField::Notes {
                    "Añadir una nota…"
                } else {
                    "Añadir una sinopsis…"
                });
            section = section.child(
                div()
                    .id(("preview-section", field as usize))
                    .pl_6()
                    .pr_1()
                    .truncate()
                    .cursor_pointer()
                    .text_sm()
                    .text_color(t.muted_foreground)
                    .hover(|v| v.text_color(t.primary))
                    .child(line.to_owned())
                    .on_click(cx.listener(move |s, _, w, cx| {
                        let input = match field {
                            TextField::Summary => {
                                s.inspector.summary_open = true;
                                &s.inspector.summary
                            }
                            TextField::Notes => {
                                s.inspector.notes_open = true;
                                &s.inspector.notes
                            }
                        };
                        input.update(cx, |f, cx| f.focus(w, cx));
                        cx.notify();
                    })),
            );
        }
        section
    }

    pub(super) fn metadata_panel(&self, w: &Window, cx: &Context<Self>) -> AnyElement {
        if let Some(field) = self.inspector.enlarged {
            return v_flex()
                .flex_1()
                .min_h_0()
                .px_4()
                .child(self.text_section(field, cx))
                .into_any_element();
        }
        let short = content_size(w).height / w.rem_size() < 28.;
        let details = v_flex()
            .w_full()
            .flex_1()
            .min_h_0()
            .px_4()
            .child(self.scene_header(cx))
            .child(self.text_section(TextField::Summary, cx))
            .child(self.text_section(TextField::Notes, cx))
            .child(self.scene_comments(cx))
            .when(short, |v| v.child(self.scene_goal(cx)))
            .overflow_y_scrollbar()
            .id(("metadata", self.inspector.id.get()));
        v_flex()
            .flex_1()
            .min_h_0()
            .child(details)
            .when(!short, |v| {
                v.child(div().flex_none().px_4().child(self.scene_goal(cx)))
            })
            .into_any_element()
    }
    fn scene_goal(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let b = self.book.read(cx);
        let id = b.selected();
        let node = b.project().node(id).unwrap();
        let d = &node.details;
        let t = cx.theme();
        let totals = b.section(id);
        let own = if id == Id::MANUSCRIPT {
            b.project().goal()
        } else {
            d.goal
        };
        let (words, goal) =
            totals.map_or((node.words, own as usize), |s| (s.covered_words, s.goal));
        let inherited = totals.filter(|s| s.goal > 0 && own == 0);
        let progress = if goal > 0 {
            word_progress(words, goal)
        } else {
            "Definir una meta".into()
        };
        let goal_field = if id == Id::MANUSCRIPT {
            Field::BookGoal
        } else {
            Field::Goal(id)
        };
        v_flex()
            .id("goal")
            .role(Role::Button)
            .cursor_pointer()
            .gap_1p5()
            .py_3()
            .border_t_1()
            .border_color(t.border)
            .test_support()
            .flex_none()
            .aria_label("Cambiar meta de palabras")
            .hover(|el| el.text_color(t.primary))
            .child(
                h_flex()
                    .justify_between()
                    .child(
                        h_flex()
                            .gap_2()
                            .text_size(rems(0.91))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(icon("target"))
                            .child(if inherited.is_some_and(|s| s.is_partial()) {
                                "Meta parcial"
                            } else if id == Id::MANUSCRIPT {
                                "Meta del manuscrito"
                            } else if node.is_folder() {
                                "Meta de la carpeta"
                            } else {
                                "Meta de la escena"
                            }),
                    )
                    .child(icon("pencil").size_3p5().text_color(t.muted_foreground)),
            )
            .child(
                div()
                    .text_size(tiny())
                    .text_color(t.muted_foreground)
                    .id("goal-progress")
                    .role(Role::Label)
                    .aria_label(progress.clone())
                    .test_support()
                    .child(progress),
            )
            .when_some(inherited, |e, totals| {
                let detail = goal_coverage(totals);
                e.child(
                    div()
                        .id("goal-coverage")
                        .role(Role::Label)
                        .aria_label(detail.clone())
                        .test_support()
                        .text_size(tiny())
                        .text_color(t.muted_foreground)
                        .child(detail),
                )
            })
            .on_click(cx.listener(move |s, _, w, cx| s.prompt(goal_field, w, cx)))
            .when(goal > 0, |e| e.child(meter(words as f32 / goal as f32, cx)))
    }
}
pub(in crate::studio) fn section_title(title: &'static str, open: bool) -> Div {
    h_flex()
        .w_full()
        .gap_2()
        .text_size(rems(1.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(
            icon(if open {
                "chevron-down"
            } else {
                "chevron-right"
            })
            .flex_none(),
        )
        .child(title)
}
fn text_area(
    input: &Entity<TextareaState>,
    title: &'static str,
    large: bool,
    cx: &App,
) -> impl IntoElement + use<> {
    let t = cx.theme();
    Textarea::new(input)
        .aria_label(title)
        .text_size(rems(0.94))
        .bg(t.background)
        .border_color(t.input)
        .text_color(t.sidebar_foreground)
        .when(large, |e| e.flex_1().min_h_0().h_full())
        .when(!large, |e| e.h(rems(7.7)))
}
