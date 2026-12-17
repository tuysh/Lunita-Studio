use super::*;

pub(super) fn monogram(title: &str, category: Category, large: bool, cx: &App) -> AnyElement {
    let color = ink(category, cx);
    let letters = title
        .split_whitespace()
        .take(2)
        .filter_map(|s| s.chars().next())
        .flat_map(char::to_uppercase)
        .take(2)
        .collect::<String>();
    let edge = if large { 5. } else { 2.08 };
    h_flex()
        .flex_none()
        .size(rems(edge))
        .justify_center()
        .rounded_full()
        .bg(color.opacity(if large { 0.12 } else { 0.10 }))
        .text_color(color)
        .when(large, |v| v.border_1().border_color(color.opacity(0.24)))
        .when(category == Category::Character, |v| {
            v.child(
                div()
                    .font_family(theme::PROSE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(rems(if large { 2.05 } else { 0.93 }))
                    .child(letters),
            )
        })
        .when(category != Category::Character, |v| {
            v.child(icon(symbol(category)).size(rems(if large { 2.25 } else { 1. })))
        })
        .into_any_element()
}

impl Atlas {
    pub(super) fn rebuild(&mut self, cx: &mut Context<Self>) {
        let query = self.query.read(cx).value().trim().to_lowercase();
        let p = self.book.read(cx).project();
        self.rows.clear();
        for group in Category::ALL {
            let matches = p
                .visible_profiles()
                .filter(|(_, r)| r.category() == group)
                .filter(|(_, r)| {
                    !self.related || self.scene.is_some_and(|id| r.scenes().contains(&id))
                })
                .filter_map(|(id, _)| p.node(id))
                .filter(|n| {
                    query.is_empty()
                        || [
                            &n.title,
                            &n.details.label,
                            &n.details.synopsis,
                            &n.details.notes,
                        ]
                        .iter()
                        .any(|s| s.to_lowercase().contains(&query))
                })
                .map(|n| n.id)
                .collect::<Vec<_>>();
            if !matches.is_empty() {
                self.rows.push(Entry::Section(group, matches.len()));
                self.rows.extend(matches.into_iter().map(Entry::Profile));
            }
        }
        if !self
            .rows
            .iter()
            .any(|e| matches!(e,Entry::Profile(id) if Some(*id)==self.current))
        {
            self.current = self.rows.iter().find_map(|e| {
                if let Entry::Profile(id) = e {
                    Some(*id)
                } else {
                    None
                }
            });
            self.links = UniformListScrollHandle::new();
        }
        self.reveal();
        cx.notify();
    }
    pub(super) fn reveal(&self) {
        if let Some(index) = self
            .rows
            .iter()
            .position(|e| matches!(e,Entry::Profile(id) if Some(*id)==self.current))
        {
            self.index
                .scroll_to_item(if index <= 1 { 0 } else { index }, ScrollStrategy::Nearest);
        }
    }
    fn row(&self, entry: Entry, owner: WeakEntity<Self>, short: bool, cx: &App) -> AnyElement {
        let t = cx.theme();
        let item = h_flex()
            .w_full()
            .h(rems(if short { 2.8 } else { 3.28 }))
            .px_1p5();
        match entry {
            Entry::Section(group, total) => item
                .child(
                    h_flex()
                        .w_full()
                        .px_3()
                        .gap_2()
                        .text_size(tiny())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink(group, cx))
                        .child(icon(symbol(group)).size_4())
                        .child(group.label())
                        .child(div().flex_1().h_px().bg(t.border))
                        .child(number(total)),
                )
                .into_any_element(),
            Entry::Profile(id) => {
                let p = self.book.read(cx).project();
                let Some(n) = p.node(id) else {
                    return item.into_any_element();
                };
                let Some(profile) = p.profile(id) else {
                    return item.into_any_element();
                };
                let active = self.current == Some(id);
                let category = profile.category();
                let total = profile
                    .scenes()
                    .iter()
                    .filter(|&&id| p.is_scene(id))
                    .count();
                item.child(
                    h_flex()
                        .id(("profile", id.get()))
                        .test_support()
                        .role(Role::ListBoxOption)
                        .aria_label(n.title.clone())
                        .aria_selected(active)
                        .w_full()
                        .h(rems(if short { 2.68 } else { 3.08 }))
                        .gap_2p5()
                        .px_2p5()
                        .rounded_lg()
                        .cursor_pointer()
                        .when(active, |v| {
                            v.bg(t.sidebar_accent)
                                .text_color(t.sidebar_accent_foreground)
                        })
                        .when(!active, |v| v.hover(|v| v.bg(t.secondary_hover)))
                        .child(monogram(&n.title, category, false, cx))
                        .child(
                            v_flex()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .text_sm()
                                        .truncate()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(n.title.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(tiny())
                                        .text_color(t.muted_foreground)
                                        .truncate()
                                        .child(if n.details.label.is_empty() {
                                            kind(category).to_owned()
                                        } else {
                                            n.details.label.clone()
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .text_size(tiny())
                                .text_color(t.muted_foreground)
                                .child(number(total)),
                        )
                        .on_click(move |_, w, cx| {
                            _ = owner.update(cx, |s, cx| s.choose(id, w, cx));
                        }),
                )
                .into_any_element()
            }
        }
    }
    pub(super) fn directory(&self, narrow: bool, short: bool, cx: &Context<Self>) -> AnyElement {
        let owner = cx.entity();
        let t = cx.theme();
        let count = self.rows.len();
        let scene = self
            .scene
            .and_then(|id| self.book.read(cx).project().node(id));
        v_flex()
            .flex_none()
            .h_full()
            .bg(t.sidebar)
            .gap_1()
            .when(narrow, |v| v.w_full())
            .when(!narrow, |v| {
                v.w(rems(17.25)).border_r_1().border_color(t.border)
            })
            .child(
                v_flex()
                    .w_full()
                    .flex_none()
                    .px_3()
                    .when(short, |v| v.flex_row().pt_1().items_center())
                    .when(!short, |v| v.pt_4())
                    .gap_2()
                    .child(
                        Input::new(&self.query)
                            .when(short, |v| v.small().flex_1().min_w_0())
                            .aria_label("Buscar en el Atlas")
                            .cleanable(true)
                            .prefix(icon("search")),
                    )
                    .when_some(scene, |v, scene| {
                        v.child(
                            Button::new("atlas-related")
                                .small()
                                .ghost()
                                .when(!short, |b| b.w_full())
                                .selected(self.related)
                                .icon(icon("link-2"))
                                .when(!short, |b| b.label("Solo en esta escena"))
                                .accessibility_label("Solo en esta escena")
                                .tooltip(format!("Solo en esta escena · {}", scene.title))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.related = !s.related;
                                    s.rebuild(cx);
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .when(count == 0, |v| {
                        v.child(
                            div()
                                .p_4()
                                .text_sm()
                                .text_color(t.muted_foreground)
                                .child("No hay perfiles en esta lista."),
                        )
                    })
                    .when(count != 0, |v| {
                        v.child(
                            uniform_list("atlas-list", count, move |range, _, cx| {
                                let s = owner.read(cx);
                                range
                                    .filter_map(|i| {
                                        s.rows
                                            .get(i)
                                            .map(|&e| s.row(e, owner.downgrade(), short, cx))
                                    })
                                    .collect()
                            })
                            .size_full()
                            .track_scroll(&self.index),
                        )
                    }),
            )
            .into_any_element()
    }
}
