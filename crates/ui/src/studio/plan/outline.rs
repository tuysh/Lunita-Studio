//! Keep the outline's folds independent of binder navigation. A folded
//! section still reports the totals of its entire subtree.
use super::{Studio, status_dot};
use crate::{theme, widgets::*};
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, Role, TestSupportExt as _, Window,
    component::{ActiveTheme, h_flex, tooltip::Tooltip, v_flex},
    div,
    prelude::*,
    rems,
};
use lunita_domain::{Id, Node};

impl Studio {
    pub(super) fn fold_all(&mut self, close: bool, w: &mut Window, cx: &mut Context<Self>) {
        let b = self.book.read(cx);
        let p = b.project();
        for (id, _) in p.rows(self.plan.root, |_| true) {
            if !id.is_root() && !p.node(id).unwrap().children.is_empty() {
                if close {
                    self.plan.folded.insert(id);
                } else {
                    self.plan.folded.remove(&id);
                }
            }
        }
        self.plan.rows_for = None;
        let parent = p
            .ancestors(b.selected())
            .into_iter()
            .rfind(|id| self.plan.folded.contains(id));
        if let Some(id) = parent {
            self.select(id, w, cx);
        } else {
            self.plan.refresh(b);
            self.plan.focus.focus(w, cx);
            cx.notify();
        }
    }

    fn fold_section(&mut self, id: Id, w: &mut Window, cx: &mut Context<Self>) {
        let closing = !self.plan.folded.remove(&id);
        if closing {
            self.plan.folded.insert(id);
        }
        self.plan.rows_for = None;
        let b = self.book.read(cx);
        if closing && b.project().ancestors(b.selected()).contains(&id) {
            self.select(id, w, cx);
        } else {
            self.plan.rebuild(b);
            self.plan.focus.focus(w, cx);
            cx.notify();
        }
    }

    pub(super) fn outline_arrow(
        &mut self,
        id: Id,
        forward: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(node) = self.book.read(cx).project().node(id) else {
            return;
        };
        if !id.is_root() && !node.children.is_empty() && self.plan.folded.contains(&id) == forward {
            self.fold_section(id, w, cx);
            return;
        }
        let next = if forward {
            node.children.first().copied()
        } else {
            node.parent.filter(|parent| !parent.is_root())
        };
        if let Some(next) = next {
            self.select(next, w, cx);
        }
    }

    fn disclosure(&self, node: &Node, owner: &Entity<Self>, cx: &App) -> AnyElement {
        let id = node.id;
        let open = !self.plan.folded.contains(&id);
        let owner = owner.downgrade();
        let t = cx.theme();
        let label = if open { "Plegar" } else { "Desplegar" };
        h_flex()
            .id(("fold", id.get()))
            .role(Role::Button)
            .aria_label(format!("{label} {}", node.title))
            .aria_expanded(open)
            .test_support()
            .size(rems(1.5))
            .flex_none()
            .justify_center()
            .rounded_md()
            .text_color(t.sidebar_foreground)
            .hover(|d| d.bg(t.primary.opacity(0.12)))
            .child(icon(if open {
                "chevron-down"
            } else {
                "chevron-right"
            }))
            .on_click(move |_, w, cx| {
                cx.stop_propagation();
                _ = owner.update(cx, |s, cx| s.fold_section(id, w, cx));
            })
            .into_any_element()
    }

    pub(super) fn table_line(
        &self,
        owner: &Entity<Self>,
        item: Option<(&Node, usize)>,
        width: f32,
        cx: &App,
    ) -> AnyElement {
        let t = cx.theme();
        let synopsis = width > 40.;
        let label = width > 50.;
        let status = width > 30.;
        let goal = width > 26.;
        let title = || {
            h_flex()
                .min_w_0()
                .when(synopsis, |v| {
                    v.w(rems((width * 0.246).clamp(11., 21.))).flex_none()
                })
                .when(!synopsis, |v| v.flex_1())
        };
        let value = |width: f32| div().w(rems(width)).flex_none().truncate();
        let mut row = h_flex()
            .size_full()
            .px_3()
            .gap_2()
            .text_size(rems(0.81))
            .text_color(t.sidebar_foreground);
        let Some((node, depth)) = item else {
            return row
                .text_color(t.muted_foreground)
                .font_weight(FontWeight::MEDIUM)
                .text_size(tiny())
                .child(title().pl_2().child("Título"))
                .when(synopsis, |r| r.child(div().flex_1().child("Sinopsis")))
                .when(label, |r| r.child(value(5.3).child("Etiqueta")))
                .when(status, |r| r.child(value(6.1).child("Estado")))
                .child(value(4.55).text_right().child("Palabras"))
                .when(goal, |r| r.child(value(4.2).text_right().child("Meta")))
                .into_any_element();
        };
        let d = &node.details;
        let section = self.book.read(cx).section(node.id);
        let own_goal = if node.id == Id::MANUSCRIPT {
            self.book.read(cx).project().goal()
        } else {
            d.goal
        };
        let (words, target) =
            section.map_or((node.words, own_goal as usize), |s| (s.words, s.goal));
        let is_group = section.is_some();
        let opened = !self.plan.folded.contains(&node.id);
        let symbol = if is_group {
            if opened { "folder-open" } else { "folder" }
        } else {
            "file-text"
        };
        let indent = depth.saturating_sub(1).min(5) as f32 * 0.83;
        row = row.child(
            title()
                .gap_1p5()
                .pl(rems(indent))
                .text_color(t.foreground)
                .when(is_group, |el| el.font_weight(FontWeight::SEMIBOLD))
                .when(!node.children.is_empty(), |el| {
                    el.child(self.disclosure(node, owner, cx))
                })
                .when(node.children.is_empty(), |el| {
                    el.child(div().w(rems(1.5)).flex_none())
                })
                .child(icon(symbol).flex_none().text_color(t.muted_foreground))
                .child(div().min_w_0().truncate().child(node.title.clone())),
        );
        if synopsis {
            let text = if let Some(section) = section
                && d.synopsis.trim().is_empty()
            {
                super::scene_count(section.scenes)
            } else {
                d.synopsis
                    .chars()
                    .take(220)
                    .collect::<String>()
                    .replace(['\r', '\n'], " ")
            };
            let owner = owner.downgrade();
            let id = node.id;
            row = row.child(
                div()
                    .id(("outline-summary", id.get()))
                    .flex_1()
                    .min_w_0()
                    .text_color(t.muted_foreground)
                    .line_height(rems(1.17))
                    .line_clamp(2)
                    .text_ellipsis()
                    .when(d.synopsis.len() > 50, |v| {
                        v.tooltip(move |w, cx| {
                            let synopsis = owner
                                .upgrade()
                                .and_then(|owner| {
                                    let book = owner.read(cx).book.read(cx);
                                    let value = &book.project().node(id)?.details.synopsis;
                                    let mut chars = value.chars();
                                    let mut snippet: String = chars.by_ref().take(500).collect();
                                    if chars.next().is_some() {
                                        snippet.push('…');
                                    }
                                    Some(snippet)
                                })
                                .unwrap_or_default();
                            Tooltip::new(synopsis)
                                .max_w(rems(24.))
                                .py_2()
                                .px_3()
                                .build(w, cx)
                        })
                    })
                    .child(text),
            );
        }
        row.when(label, |r| {
            r.child(value(5.3).text_color(theme::tag(cx)).child(d.label.clone()))
        })
        .when(status, |r| {
            r.child(h_flex().w(rems(6.1)).flex_none().gap_1p5().when(
                !is_group || d.status != lunita_domain::Status::Idea,
                |v| {
                    v.child(status_dot(d.status, cx))
                        .child(div().min_w_0().truncate().child(d.status.label()))
                },
            ))
        })
        .child(
            value(4.55)
                .text_right()
                .when(is_group, |v| {
                    v.font_weight(FontWeight::SEMIBOLD).text_color(t.foreground)
                })
                .id(("words", node.id.get()))
                .role(Role::Label)
                .aria_label(word_label(words))
                .test_support()
                .child(number(words)),
        )
        .when(goal, |r| {
            let inherited = section.filter(|_| target > 0 && own_goal == 0);
            let description = match inherited {
                Some(s) if s.is_partial() => format!(
                    "Meta parcial de {} · {}",
                    word_label(target),
                    goal_coverage(s)
                ),
                Some(_) => format!("Suma de metas · {}", word_label(target)),
                None if target == 0 => "Sin meta".into(),
                None => format!("Meta de {}", word_label(target)),
            };
            r.child(
                v_flex()
                    .w(rems(4.2))
                    .flex_none()
                    .items_end()
                    .justify_center()
                    .line_height(rems(1.05))
                    .id(("goal", node.id.get()))
                    .role(Role::Label)
                    .aria_label(description.clone())
                    .test_support()
                    .when(target > 0, |v| {
                        v.tooltip(move |w, cx| Tooltip::new(description.clone()).build(w, cx))
                    })
                    .child(
                        div()
                            .max_w_full()
                            .truncate()
                            .when(is_group && target > 0, |v| {
                                v.font_weight(FontWeight::SEMIBOLD).text_color(t.foreground)
                            })
                            .when(target == 0, |v| {
                                v.text_color(t.muted_foreground).text_size(tiny())
                            })
                            .child(if target > 0 {
                                number(target)
                            } else {
                                "—".into()
                            }),
                    )
                    .when_some(inherited, |v, totals| {
                        v.child(
                            div()
                                .text_size(rems(0.73))
                                .text_color(t.muted_foreground)
                                .child(if totals.is_partial() {
                                    "Parcial"
                                } else {
                                    "Suma"
                                }),
                        )
                    }),
            )
        })
        .into_any_element()
    }
}
