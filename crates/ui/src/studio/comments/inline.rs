//! Scene review stays next to the manuscript. The full browser handles search
//! and linking comments whose original text has been removed.
use super::*;
use crate::studio::inspector::details::section_title;
use gpui_kit::{
    Div,
    component::menu::{DropdownMenu, PopupMenuItem},
};

impl Studio {
    pub(in crate::studio) fn scene_comments(&self, cx: &Context<Self>) -> Div {
        let b = self.book.read(cx);
        let id = b.selected();
        let comments = b.project().comments(id);
        let pending = comments.map_or(0, |c| c.pending());
        let t = cx.theme();
        let open = self.inspector.comments_open;
        let head = h_flex()
            .w_full()
            .child(
                Button::new("fold-comments")
                    .ghost()
                    .px_0()
                    .flex_1()
                    .min_w_0()
                    .accessibility_label(format!("Comentarios · {pending} pendientes"))
                    .aria_expanded(open)
                    .child(section_title("Comentarios", open).when(pending > 0, |v| {
                        v.child(
                            div()
                                .px_1p5()
                                .rounded_md()
                                .text_sm()
                                .text_color(t.primary)
                                .bg(t.primary.opacity(0.1))
                                .child(if pending > 99 {
                                    "99+".to_owned()
                                } else {
                                    number(pending)
                                }),
                        )
                    }))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.inspector.comments_open = !s.inspector.comments_open;
                        cx.notify();
                    })),
            )
            .child(
                tool(
                    "inspector-add-comment",
                    "plus",
                    self.tip(crate::studio::NewComment),
                )
                .small()
                .on_click(cx.listener(|s, _, w, cx| s.comments(true, w, cx))),
            );
        let section = v_flex().w_full().flex_none().py_3().child(head);
        if !open {
            return section;
        }
        let resolved = self.inspector.resolved;
        let tab = |name, label, done| {
            let active = resolved == done;
            div()
                .border_b_2()
                .border_color(if active { t.primary } else { t.border })
                .child(
                    Button::new(name)
                        .ghost()
                        .small()
                        .px_2()
                        .accessibility_label(label)
                        .aria_selected(active)
                        .child(
                            div()
                                .text_sm()
                                .text_color(if active {
                                    t.primary
                                } else {
                                    t.muted_foreground
                                })
                                .when(active, |v| v.font_weight(FontWeight::SEMIBOLD))
                                .child(label),
                        )
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.inspector.resolved = done;
                            cx.notify();
                        })),
                )
        };
        let tabs = h_flex()
            .items_end()
            .w_full()
            .child(tab("scene-pending", "Pendientes", false))
            .child(tab("scene-resolved", "Resueltos", true))
            .child(div().flex_1().border_b_2().border_color(t.border));
        let editor = self.editor.read(cx);
        let caret =
            (self.plan.mode == Mode::Write && editor.id == id).then(|| editor.position().range());
        let mut notes: Vec<_> = comments
            .into_iter()
            .flat_map(|c| c.all())
            .filter(|n| n.resolved() == resolved)
            .collect();
        // Only the first few rows need layout while typing. The browser
        // virtualizes the full list and can search the rest of the project.
        const PREVIEW: usize = 6;
        let order = |n: &&Comment| (n.range().map_or(usize::MAX, |r| r.start), n.id());
        let more = notes.len() > PREVIEW;
        if more {
            notes.select_nth_unstable_by_key(PREVIEW, order);
            notes.truncate(PREVIEW);
        }
        notes.sort_unstable_by_key(order);
        let mut list = section.child(tabs);
        if notes.is_empty() {
            return list.child(div().py_3().text_sm().text_color(t.muted_foreground).child(
                if resolved {
                    "Aún no hay comentarios resueltos."
                } else {
                    "Selecciona un fragmento del texto y pulsa + para comentarlo."
                },
            ));
        }
        for note in notes {
            list = list.child(self.inline_comment(
                Key(id, note.id()),
                note,
                at_cursor(caret.as_ref(), note),
                cx,
            ));
        }
        list.when(more, |v| {
            v.child(
                Button::new("browse-comments")
                    .ghost()
                    .small()
                    .label("Ver todos los comentarios")
                    .on_click(cx.listener(|s, _, w, cx| s.comment_dialog(Screen::List, w, cx))),
            )
        })
    }

    fn inline_comment(&self, key: Key, note: &Comment, current: bool, cx: &Context<Self>) -> Div {
        let t = cx.theme();
        let linked = note.range().is_some();
        let done = note.resolved();
        let body = view::brief(note.note());
        let owner = cx.weak_entity();
        let quote = format!("«{}»", view::brief(note.excerpt()));
        let passage = v_flex()
            .id(("scene-comment", key.1))
            .test_support()
            .role(Role::Button)
            .aria_label(format!("{quote} · {body}"))
            .cursor_pointer()
            .gap_0p5()
            .pl_3()
            .border_l_2()
            .border_color(if current {
                theme::comment(cx)
            } else {
                t.muted_foreground.opacity(0.45)
            })
            .hover(|v| v.text_color(t.primary))
            .child(
                div()
                    .truncate()
                    .italic()
                    .text_size(tiny())
                    .text_color(t.muted_foreground)
                    .child(if linked {
                        quote
                    } else {
                        format!("Sin vínculo · {quote}")
                    }),
            )
            .child(div().text_sm().line_clamp(3).text_ellipsis().child(body))
            .on_click(cx.listener(move |s, _, w, cx| {
                if let Some(note) = key.note(s.book.read(cx).project()) {
                    if let Some(range) = note.range() {
                        s.open_passage(key.0, Some(range), w, cx);
                    } else {
                        s.comment_dialog(Screen::Write(Some(key)), w, cx);
                    }
                }
            }));
        let toggle = tool(
            ("scene-resolve", key.1),
            if done { "rotate-ccw" } else { "check" },
            if done {
                "Reabrir comentario"
            } else {
                "Resolver comentario"
            },
        )
        .small()
        .label(if done { "Reabrir" } else { "Resolver" })
        .text_color(t.primary)
        .on_click(cx.listener(move |s, _, w, cx| {
            if let Err(e) = s.change_comment(w, cx, |b| b.resolve_comment(key.0, key.1, !done)) {
                s.notice = Some(e.to_string());
                cx.notify();
            }
        }));
        let more = tool(
            ("scene-more", key.1),
            "ellipsis",
            "Más opciones del comentario",
        )
        .small()
        .dropdown_menu(move |menu, w, _| {
            let mut menu = fit_menu(menu, w);
            for (label, screen) in [
                ("Leer y editar", Screen::Write(Some(key))),
                ("Ver todos los comentarios", Screen::List),
                ("Eliminar comentario…", Screen::Delete(key)),
            ] {
                let owner = owner.clone();
                menu = menu.item(PopupMenuItem::new(label).on_click(move |_, w, cx| {
                    _ = owner.update(cx, |s, cx| s.comment_dialog(screen, w, cx));
                }));
            }
            menu
        });
        v_flex()
            .pt_3()
            .pb_1()
            .gap_1()
            .border_b_1()
            .border_color(t.border)
            .child(passage)
            .child(h_flex().pl_1().justify_between().child(toggle).child(more))
    }
}
