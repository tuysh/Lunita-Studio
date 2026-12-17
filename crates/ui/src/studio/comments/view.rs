use super::*;

fn brief(text: &str) -> String {
    text.trim()
        .chars()
        .take(180)
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .collect()
}

impl Margin {
    fn row(
        &self,
        key: Key,
        index: usize,
        small: bool,
        cx: &App,
        owner: WeakEntity<Self>,
    ) -> AnyElement {
        let p = self.book.read(cx).project();
        let Some(note) = key.note(p) else {
            return div().into_any_element();
        };
        let title = p.node(key.0).unwrap().title.clone();
        let t = cx.theme();
        let detached = note.range().is_none();
        let current = self.at_cursor(key.0, note);
        let target = owner.clone();
        let body = brief(note.note());
        let text = v_flex()
            .min_w_0()
            .flex_1()
            .gap_0p5()
            .id(("comment", index))
            .test_support()
            .role(Role::Button)
            .aria_label(format!("{title} · {body}"))
            .cursor_pointer()
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .text_size(tiny())
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::comment(cx))
                            .child(title),
                    )
                    .when(current, |row| {
                        row.child(
                            div()
                                .flex_none()
                                .text_color(theme::comment(cx))
                                .child("· En el cursor"),
                        )
                    })
                    .when(detached, |row| {
                        row.child(
                            div()
                                .flex_none()
                                .text_color(t.muted_foreground)
                                .child("Sin vínculo"),
                        )
                    }),
            )
            .child(div().truncate().text_sm().child(body))
            .child(
                div()
                    .truncate()
                    .text_size(tiny())
                    .text_color(t.muted_foreground)
                    .child(format!("«{}»", brief(note.excerpt()))),
            )
            .on_click(move |_, w, cx| {
                _ = target.update(cx, |s, cx| s.visit(key, w, cx));
            });
        let done = note.resolved();
        let target = owner.clone();
        let toggle = tool(
            ("resolve-comment", index),
            if done { "rotate-ccw" } else { "check" },
            if done {
                "Reabrir comentario"
            } else {
                "Resolver comentario"
            },
        )
        .small()
        .when(!small, |b| {
            b.label(if done { "Reabrir" } else { "Resolver" })
        })
        .on_click(move |_, w, cx| {
            _ = target.update(cx, |s, cx| {
                s.apply(w, cx, |b| b.resolve_comment(key.0, key.1, !done))
            });
        });
        let target = owner.clone();
        let edit = tool(
            ("edit-comment", index),
            "pencil",
            "Leer y editar comentario",
        )
        .small()
        .on_click(move |_, w, cx| {
            _ = target.update(cx, |s, cx| s.show(Screen::Write(Some(key)), w, cx));
        });
        let target = owner.clone();
        let remove = tool(("delete-comment", index), "trash", "Eliminar comentario…")
            .small()
            .on_click(move |_, w, cx| {
                _ = target.update(cx, |s, cx| s.show(Screen::Delete(key), w, cx));
            });
        h_flex()
            .gap_1()
            .w_full()
            .h(rems(if small { 4.6 } else { 5.5 }))
            .pl_3()
            .pr_2()
            .border_b_1()
            .border_color(t.border)
            .id(("comment-row", index))
            .hover(|v| v.bg(t.sidebar.opacity(0.7)))
            .child(text)
            .when(
                detached && self.passage.is_some() && key.0 == self.scene,
                |v| {
                    v.child(
                        tool(("link-comment", index), "link-2", "Vincular a la selección")
                            .small()
                            .on_click(move |_, w, cx| {
                                _ = owner.update(cx, |s, cx| s.link(Some(key), "", w, cx));
                            }),
                    )
                },
            )
            .child(toggle)
            .child(edit)
            .child(remove)
            .into_any_element()
    }

    fn list(&self, w: &Window, cx: &Context<Self>) -> AnyElement {
        let p = self.book.read(cx).project();
        let filter = search_key(self.filter.read(cx).value().trim());
        let (rows, counts) = self.entries(p, &filter);
        let search = self.project || counts.iter().sum::<usize>() > 4 || !filter.is_empty();
        let small = w.viewport_size().width / w.rem_size() < 40.;
        let available = w.viewport_size().height / w.rem_size();
        let t = cx.theme();
        let compact = available < 18.;
        let scope = h_flex()
            .gap_1()
            .flex_none()
            .when(!p.in_trash(self.scene), |v| {
                v.child(
                    Button::new("comments-current")
                        .ghost()
                        .small()
                        .label("Documento")
                        .selected(!self.project)
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.project = false;
                            s.reset_list(cx);
                        })),
                )
            })
            .child(
                Button::new("comments-project")
                    .ghost()
                    .small()
                    .label("Proyecto")
                    .selected(self.project)
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.project = true;
                        s.reset_list(cx);
                    })),
            )
            .when(compact && self.passage.is_some(), |row| {
                row.child(
                    tool("comment-add", "message-square-plus", self.shortcut.clone())
                        .small()
                        .on_click(cx.listener(|s, _, w, cx| s.show(Screen::Write(None), w, cx))),
                )
            });
        let state = h_flex()
            .gap_1()
            .flex_none()
            .child(
                Button::new("comments-pending")
                    .ghost()
                    .small()
                    .label(format!("Pendientes  {}", number(counts[0])))
                    .selected(!self.resolved)
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.resolved = false;
                        s.reset_list(cx);
                    })),
            )
            .child(
                Button::new("comments-resolved")
                    .ghost()
                    .small()
                    .label(format!("Resueltos  {}", number(counts[1])))
                    .selected(self.resolved)
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.resolved = true;
                        s.reset_list(cx);
                    })),
            );
        let head = h_flex()
            .w_full()
            .gap_1()
            .flex_wrap()
            .justify_between()
            .child(scope)
            .child(state);
        let missing = rows
            .iter()
            .any(|k| k.note(p).is_some_and(|n| n.range().is_none()));
        let empty = rows.is_empty();
        let first = rows.first().copied();
        let content = if empty {
            let text = if !filter.is_empty() {
                "Sin coincidencias"
            } else if self.resolved {
                "Sin comentarios resueltos"
            } else {
                "Sin comentarios pendientes"
            };
            v_flex()
                .w_full()
                .gap_2()
                .items_center()
                .justify_center()
                .when(compact, |v| v.py_1())
                .when(!compact, |v| v.py_5())
                .child(
                    icon("message-square-text")
                        .size_6()
                        .text_color(theme::comment(cx)),
                )
                .child(
                    div()
                        .id("comments-empty")
                        .test_support()
                        .role(Role::Label)
                        .aria_label(text)
                        .text_sm()
                        .child(text),
                )
                .into_any_element()
        } else {
            let row = if small { 4.6 } else { 5.5 };
            let overhead = if compact {
                8.
            } else if small {
                16.
            } else {
                12.
            };
            let height = (available - overhead - if search { 2.75 } else { 0. })
                .clamp(row + 0.12, 25.3)
                .min(rows.len() as f32 * row + 0.15);
            let owner = cx.entity();
            div()
                .w_full()
                .flex_none()
                .rounded_lg()
                .overflow_hidden()
                .border_1()
                .border_color(t.border)
                .h(rems(height))
                .child(
                    uniform_list("comments-list", rows.len(), move |range, _, cx| {
                        owner.read_with(cx, |s, cx| {
                            range
                                .map(|i| s.row(rows[i], i, small, cx, owner.downgrade()))
                                .collect::<Vec<_>>()
                        })
                    })
                    .track_scroll(&self.scroll)
                    .size_full(),
                )
                .into_any_element()
        };
        let hint = if compact {
            self.shortcut.clone()
        } else if missing {
            "Para volver a vincular, selecciona texto en el mismo documento y usa el botón de enlace.".to_string()
        } else if self.passage.is_none() {
            format!("Selecciona texto y usa «{}».", self.shortcut)
        } else {
            "Los comentarios quedan fuera de la compilación.".into()
        };
        v_flex()
            .gap_3()
            .w_full()
            .when(compact, |v| v.gap_1())
            .child(head)
            .when(search, |col| {
                col.child(
                    div()
                        .capture_action(cx.listener(move |s, _: &Enter, w, cx| {
                            if s.filter.focus_handle(cx).is_focused(w) {
                                cx.stop_propagation();
                                if let Some(key) = first {
                                    s.visit(key, w, cx);
                                }
                            }
                        }))
                        .child(
                            Input::new(&self.filter)
                                .aria_label("Buscar comentarios")
                                .when(compact, |f| f.small()),
                        ),
                )
            })
            .child(content)
            .when(!compact || (empty && !search), |v| {
                v.child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .justify_between()
                        .child(
                            div()
                                .text_size(tiny())
                                .text_color(t.muted_foreground)
                                .min_w_0()
                                .flex_1()
                                .child(hint),
                        )
                        .when(!compact && self.passage.is_some(), |row| {
                            row.child(
                                Button::new("comment-add")
                                    .primary()
                                    .icon(icon("message-square-plus"))
                                    .label("Comentar")
                                    .on_click(cx.listener(|s, _, w, cx| {
                                        s.show(Screen::Write(None), w, cx)
                                    })),
                            )
                        }),
                )
            })
            .into_any_element()
    }
    fn form(&self, key: Option<Key>, delete: bool, w: &Window, cx: &Context<Self>) -> AnyElement {
        let p = self.book.read(cx).project();
        let note = key.and_then(|k| k.note(p));
        let scene = key.map_or(self.scene, |k| k.0);
        let title = p.node(scene).map(|n| n.title.clone()).unwrap_or_default();
        let t = cx.theme();
        let quote = note
            .map(Comment::excerpt)
            .or_else(|| self.passage.as_ref().map(|p| p.quote.as_str()))
            .unwrap_or("");
        let small = w.viewport_size().width / w.rem_size() < 31.;
        let short = w.viewport_size().height / w.rem_size() < 29.;
        let compact = w.viewport_size().height / w.rem_size() < 20.;
        let ink = theme::comment(cx);
        let block = v_flex()
            .w_full()
            .gap_1()
            .border_l_2()
            .border_color(ink)
            .bg(ink.opacity(0.06))
            .px_3()
            .when(!compact, |v| v.py_2())
            .when(!compact, |v| {
                v.child(
                    div()
                        .truncate()
                        .text_size(tiny())
                        .text_color(ink)
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
            })
            .child(
                div()
                    .truncate()
                    .font_family(theme::PROSE)
                    .child(format!("«{}»", brief(quote))),
            );
        let action = if delete {
            Button::new("comment-remove").danger().label("Eliminar")
        } else {
            Button::new("comment-save")
                .primary()
                .label(if key.is_some() {
                    "Guardar cambios"
                } else {
                    "Guardar"
                })
                .tooltip("Guardar · Ctrl+Enter")
        }
        .on_click(cx.listener(|s, _, w, cx| s.commit(w, cx)));
        v_flex()
            .w_full()
            .gap_3()
            .when(compact, |v| v.gap_1p5())
            .child(block)
            .when(delete, |v| {
                v.child(
                    div()
                        .truncate()
                        .text_sm()
                        .child(brief(note.map_or("", Comment::note))),
                )
                .child(
                    div()
                        .text_sm()
                        .child("Se borrará la nota para siempre. El texto se conservará."),
                )
            })
            .when(!delete, |v| {
                v.capture_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.key == "enter" && e.keystroke.modifiers.control {
                        cx.stop_propagation();
                        w.prevent_default();
                        s.commit(w, cx);
                    }
                }))
                .child(
                    Textarea::new(&self.input)
                        .aria_label("Comentario privado")
                        .text_sm()
                        .h(rems(if compact {
                            3.5
                        } else if short {
                            4.
                        } else {
                            7.2
                        })),
                )
            })
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .justify_end()
                    .when(!delete && !small, |v| {
                        v.child(
                            div()
                                .flex_1()
                                .text_size(tiny())
                                .text_color(t.muted_foreground)
                                .child("Privado · Ctrl+Enter"),
                        )
                    })
                    .child(
                        Button::new("comment-back")
                            .outline()
                            .label("Cancelar")
                            .when(compact, |b| b.small())
                            .on_click(cx.listener(|s, _, w, cx| s.back(w, cx))),
                    )
                    .child(action.when(compact, |b| b.small())),
            )
            .into_any_element()
    }
}
impl Render for Margin {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.screen {
            Screen::List => self.list(w, cx),
            Screen::Write(key) => self.form(key, false, w, cx),
            Screen::Delete(key) => self.form(Some(key), true, w, cx),
        };
        v_flex()
            .w_full()
            .gap_2()
            .flex_none()
            .child(body)
            .when_some(self.error.clone(), |v, e| {
                v.child(div().text_sm().text_color(cx.theme().danger).child(e))
            })
    }
}
