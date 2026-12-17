use super::directory::monogram;
use super::*;

impl Atlas {
    fn columns(&self, width: f32, p: &Project) -> (Vec<Id>, usize, usize, usize) {
        let ids = p
            .visible_profiles()
            .filter(|(_, r)| r.category() == self.group)
            .map(|(id, _)| id)
            .collect::<Vec<_>>();
        // Keep a readable scene name even at 200% interface scaling.
        let step = ((width - (width * 0.32).clamp(10., 25.)) / 8.5)
            .floor()
            .clamp(1., 10.) as usize;
        let first = self.start.min(ids.len().saturating_sub(1)) / step * step;
        let last = (first + step).min(ids.len());
        (ids[first..last].to_vec(), first, step, ids.len())
    }
    pub(super) fn matrix_view(&self, width: f32, short: bool, cx: &Context<Self>) -> AnyElement {
        let p = self.book.read(cx).project();
        let t = cx.theme();
        let compact = width < 39.;
        let (ids, start, step, total) = self.columns(width, p);
        let column =
            ((width - (width * 0.32).clamp(10., 25.)) / ids.len().max(1) as f32).clamp(5.6, 13.);
        let color = ink(self.group, cx);
        let mut tools = h_flex()
            .flex_none()
            .w_full()
            .h(rems(if short { 2. } else { 3.25 }))
            .px_3()
            .gap_1();
        for (i, group) in Category::ALL.into_iter().enumerate() {
            let caption = group.label();
            tools = tools.child(
                Button::new(("map-group", i))
                    .ghost()
                    .small()
                    .icon(icon(symbol(group)))
                    .when(!compact, |b| b.label(caption))
                    .selected(self.group == group)
                    .accessibility_label(caption)
                    .tooltip(caption)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.group = group;
                        s.start = 0;
                        cx.notify();
                    })),
            );
        }
        tools = tools
            .child(div().flex_1())
            .when(width > 58., |v| {
                v.child(
                    div()
                        .text_size(tiny())
                        .mr_3()
                        .text_color(t.muted_foreground)
                        .child("Pulsa una casilla para vincular o desvincular."),
                )
            })
            .when(total > step, |v| {
                v.child(
                    tool("map-prev", "chevron-left", "Columnas anteriores")
                        .small()
                        .disabled(start == 0)
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.start = start.saturating_sub(step);
                            cx.notify();
                        })),
                )
                .child(div().text_size(tiny()).child(format!(
                    "{}–{} de {}",
                    number(start + 1),
                    number(start + ids.len()),
                    number(total)
                )))
                .child(
                    tool("map-next", "chevron-right", "Columnas siguientes")
                        .small()
                        .disabled(start + step >= total)
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.start = start + step;
                            cx.notify();
                        })),
                )
            });
        let show_synopsis = width - column * ids.len() as f32 > 40.;
        let mut head = h_flex()
            .w_full()
            .h(rems(if short { 2.53 } else { 4.62 }))
            .flex_none()
            .bg(t.sidebar)
            .border_y_1()
            .border_color(t.border)
            .child(
                v_flex()
                    .min_w_0()
                    .flex_1()
                    .pl_4()
                    .when(show_synopsis, |v| v.flex_none().w(rems(17.)))
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Manuscrito"),
                    )
                    .child(
                        div()
                            .text_size(tiny())
                            .text_color(t.muted_foreground)
                            .child(occurrences(self.scenes.len())),
                    ),
            );
        if show_synopsis {
            head = head.child(
                div()
                    .flex_1()
                    .pl_2()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Sinopsis"),
            );
        }
        for &id in &ids {
            let Some(n) = p.node(id) else {
                continue;
            };
            head = head.child(
                v_flex()
                    .w(rems(column))
                    .flex_none()
                    .px_1()
                    .h_full()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .id(("column", id.get()))
                    .role(Role::Button)
                    .test_support()
                    .aria_label(n.title.clone())
                    .border_l_1()
                    .border_color(t.border)
                    .cursor_pointer()
                    .hover(|v| v.bg(t.secondary_hover))
                    .when(!short, |v| {
                        v.child(monogram(&n.title, self.group, false, cx))
                    })
                    .child(
                        div()
                            .text_center()
                            .truncate()
                            .w_full()
                            .text_size(tiny())
                            .font_weight(FontWeight::MEDIUM)
                            .child(n.title.clone()),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.related = false;
                        s.query.update(cx, |q, cx| q.set_value("", w, cx));
                        s.rebuild(cx);
                        s.choose(id, w, cx);
                    })),
            );
        }
        let owner = cx.entity();
        let list = uniform_list("map-rows", self.scenes.len(), move |range, _, cx| {
            let s = owner.read(cx);
            let b = s.book.read(cx);
            let p = b.project();
            let t = cx.theme();
            let mut rows = vec![];
            for i in range {
                let Some(&id) = s.scenes.get(i) else {
                    continue;
                };
                let Some(n) = p.node(id) else {
                    continue;
                };
                let parent = n
                    .parent
                    .and_then(|id| p.node(id))
                    .map(|n| n.title.clone())
                    .unwrap_or_default();
                let open = owner.downgrade();
                let mut row = h_flex()
                    .w_full()
                    .h(rems(if short { 3.1 } else { 3.85 }))
                    .border_b_1()
                    .border_color(t.border)
                    .when(s.scene == Some(id), |v| {
                        v.bg(t.sidebar_accent.opacity(0.44))
                    })
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .gap_3()
                            .px_3()
                            .when(show_synopsis, |v| v.flex_none().w(rems(17.)))
                            .id(("map-scene", id.get()))
                            .test_support()
                            .role(Role::Button)
                            .aria_label(n.title.clone())
                            .cursor_pointer()
                            .hover(|v| v.bg(t.secondary_hover))
                            .child(
                                div()
                                    .text_size(tiny())
                                    .text_color(t.primary)
                                    .child(scene_number(i + 1)),
                            )
                            .child(
                                v_flex()
                                    .gap_0p5()
                                    .min_w_0()
                                    .flex_1()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(n.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(tiny())
                                            .text_color(t.muted_foreground)
                                            .child(parent),
                                    ),
                            )
                            .on_click(move |_, w, cx| {
                                _ = open.update(cx, |s, cx| s.open(id, w, cx));
                            }),
                    );
                if show_synopsis {
                    row = row.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .pl_2()
                            .pr_3()
                            .text_size(tiny())
                            .text_color(t.muted_foreground)
                            .line_clamp(2)
                            .child(n.details.synopsis.chars().take(360).collect::<String>()),
                    );
                }
                for &profile in &ids {
                    let Some(entry) = p.profile(profile) else {
                        continue;
                    };
                    let linked = entry.scenes().contains(&id);
                    let name = &p.node(profile).unwrap().title;
                    let action = if linked { "Desvincular" } else { "Vincular" };
                    let tip = format!("{action} · {name} · {}", n.title);
                    let change = owner.downgrade();
                    let key =
                        gpui_kit::SharedString::from(format!("map-{}-{}", id.get(), profile.get()));
                    row = row.child(
                        h_flex()
                            .h_full()
                            .w(rems(column))
                            .flex_none()
                            .justify_center()
                            .border_l_1()
                            .border_color(t.border)
                            .when(linked, |v| v.bg(color.opacity(0.065)))
                            .child(
                                Button::new(key)
                                    .ghost()
                                    .selected(linked)
                                    .w(rems((column - 1.5).clamp(2., 5.)))
                                    .icon(icon(if linked { "check" } else { "plus" }).text_color(
                                        if linked { color } else { t.muted_foreground },
                                    ))
                                    .tooltip(tip.clone())
                                    .accessibility_label(tip)
                                    .on_click(move |_, w, cx| {
                                        _ = change.update(cx, |s, cx| {
                                            s.link(profile, id, !linked, w, cx)
                                        });
                                    }),
                            ),
                    );
                }
                rows.push(row);
            }
            rows
        })
        .size_full()
        .track_scroll(&self.grid);
        let empty = if self.scenes.is_empty() {
            Some("Añade una escena al manuscrito para ver el mapa.")
        } else if total == 0 {
            Some("Añade un perfil en esta categoría para empezar a vincular escenas.")
        } else {
            None
        };
        v_flex()
            .size_full()
            .child(tools)
            .when_some(empty, |v, txt| {
                v.child(
                    div()
                        .text_sm()
                        .text_color(t.muted_foreground)
                        .p_4()
                        .child(txt),
                )
            })
            .when(empty.is_none(), |v| {
                v.child(head).child(div().flex_1().min_h_0().child(list))
            })
            .into_any_element()
    }
}
