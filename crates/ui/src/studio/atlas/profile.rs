use super::directory::monogram;
use super::*;
use gpui_kit::component::scroll::ScrollableElement as _;
use lunita_domain::Node;

impl Atlas {
    fn appearances(&self, id: Id, wide: bool, cx: &Context<Self>) -> AnyElement {
        let p = self.book.read(cx).project();
        let t = cx.theme();
        let Some(profile) = p.profile(id) else {
            return div().into_any_element();
        };
        let visible: Vec<_> = self
            .scenes
            .iter()
            .copied()
            .filter(|i| profile.scenes().contains(i))
            .collect();
        let total = visible.len();
        let owner = cx.entity();
        let list = uniform_list("appearances", total, move |range, _, cx| {
            let mut rows = vec![];
            let view = owner.read(cx);
            let b = view.book.read(cx);
            let p = b.project();
            let t = cx.theme();
            for index in range {
                let Some(&scene) = visible.get(index) else {
                    continue;
                };
                let Some(n) = p.node(scene) else {
                    continue;
                };
                let current = view.scene == Some(scene);
                let order = scene_number(b.scene_number(scene).unwrap_or_default());
                let parent = n
                    .parent
                    .and_then(|id| p.node(id))
                    .map(|n| n.title.clone())
                    .unwrap_or_default();
                let open = owner.downgrade();
                rows.push(
                    h_flex().w_full().px_2().h(rems(4.15)).child(
                        h_flex()
                            .w_full()
                            .h(rems(3.89))
                            .px_3()
                            .gap_2p5()
                            .rounded_lg()
                            .id(("appearance", scene.get()))
                            .test_support()
                            .role(Role::Button)
                            .aria_label(format!("Abrir {}", n.title))
                            .cursor_pointer()
                            .when(current, |r| r.bg(t.sidebar_accent))
                            .when(!current, |r| r.hover(|r| r.bg(t.secondary_hover)))
                            .child(
                                div()
                                    .text_size(tiny())
                                    .text_color(t.primary)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(order),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .truncate()
                                            .text_sm()
                                            .child(n.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(tiny())
                                            .truncate()
                                            .text_color(t.muted_foreground)
                                            .child(if current {
                                                "Escena actual".to_owned()
                                            } else {
                                                parent
                                            }),
                                    ),
                            )
                            .child(
                                icon("arrow-up-right")
                                    .size_3p5()
                                    .text_color(t.muted_foreground),
                            )
                            .on_click(move |_, w, cx| {
                                _ = open.update(cx, |s, cx| s.open(scene, w, cx));
                            }),
                    ),
                );
            }
            rows
        })
        .size_full()
        .track_scroll(&self.links);
        v_flex()
            .flex_none()
            .bg(t.sidebar.opacity(0.50))
            .when(wide, |v| {
                v.h_full().w(rems(19.5)).border_l_1().border_color(t.border)
            })
            .when(!wide, |v| {
                v.w_full()
                    .h(rems(if total == 0 {
                        9.
                    } else {
                        6.5 + 4.15 * total.min(5) as f32
                    }))
                    .border_t_1()
                    .border_color(t.border)
            })
            .child(
                h_flex()
                    .flex_none()
                    .px_4()
                    .pt_4()
                    .pb_2()
                    .gap_2()
                    .child(icon("route").text_color(t.primary))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Apariciones"),
                    )
                    .child(
                        div()
                            .rounded_full()
                            .px_2()
                            .bg(t.muted)
                            .text_size(tiny())
                            .text_color(t.muted_foreground)
                            .child(number(total)),
                    ),
            )
            .child(
                div().px_4().py_2().flex_none().child(
                    Button::new("atlas-link")
                        .w_full()
                        .outline()
                        .icon(icon("link-2"))
                        .label("Vincular escenas")
                        .on_click(cx.listener(move |s, _, w, cx| s.pick_links(id, w, cx))),
                ),
            )
            .when(total == 0, |v| {
                v.child(
                    div()
                        .px_4()
                        .pt_2()
                        .text_sm()
                        .text_color(t.muted_foreground)
                        .child("Aún no hay escenas vinculadas."),
                )
            })
            .when(total > 0, |v| v.child(div().flex_1().min_h_0().child(list)))
            .into_any_element()
    }
    fn overlaps(&self, id: Id, cx: &Context<Self>) -> AnyElement {
        let p = self.book.read(cx).project();
        let pairs = p.overlaps(id);
        if pairs.is_empty() {
            return div().into_any_element();
        }
        let t = cx.theme();
        let mut chips = h_flex().gap_2().flex_wrap().w_full();
        for (other, count) in pairs.into_iter().take(8) {
            let n = p.node(other).unwrap();
            let c = p.profile(other).unwrap().category();
            let hint = format!("{} · {} en común", n.title, occurrences(count));
            chips = chips.child(
                Button::new(("shared-scenes", other.get()))
                    .outline()
                    .tooltip(hint.clone())
                    .accessibility_label(hint)
                    .child(
                        h_flex()
                            .gap_1p5()
                            .text_size(tiny())
                            .child(icon(symbol(c)).size_3p5().text_color(ink(c, cx)))
                            .child(div().max_w(rems(9.)).truncate().child(n.title.clone()))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ink(c, cx))
                                    .child(number(count)),
                            ),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.related = false;
                        s.query.update(cx, |q, cx| q.set_value("", w, cx));
                        s.rebuild(cx);
                        s.choose(other, w, cx);
                    })),
            );
        }
        v_flex()
            .w_full()
            .gap_3()
            .flex_none()
            .border_t_1()
            .border_color(t.border)
            .pt_5()
            .child(
                div()
                    .text_size(rems(0.85))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Escenas en común"),
            )
            .child(chips)
            .into_any_element()
    }
    fn portrait(&self, n: &Node, c: Category, compact: bool, cx: &Context<Self>) -> AnyElement {
        let id = n.id;
        let t = cx.theme();
        let color = ink(c, cx);
        let [_, intro, conflict] = fields(c);
        let prose = |heading: &'static str, text: &str, hint: &'static str| {
            let empty = text.trim().is_empty();
            v_flex()
                .w_full()
                .gap_2()
                .flex_none()
                .child(
                    div()
                        .text_size(rems(0.85))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color)
                        .child(heading),
                )
                .child(
                    div()
                        .font_family(theme::PROSE)
                        .text_size(rems(if compact { 1.04 } else { 1.18 }))
                        .line_height(rems(if compact { 1.52 } else { 1.81 }))
                        .when(empty, |v| v.text_color(t.muted_foreground).italic())
                        .line_clamp(8)
                        .child(if empty {
                            hint.to_owned()
                        } else {
                            text.chars().take(1800).collect()
                        }),
                )
        };
        let tag = if n.details.label.trim().is_empty() {
            kind(c).to_owned()
        } else {
            n.details.label.clone()
        };
        let dossier = Button::new("open-research")
            .ghost()
            .icon(icon("notebook-tabs"))
            .when(!compact, |b| b.label("Abrir en Investigación"))
            .accessibility_label("Abrir en Investigación")
            .tooltip("Abrir el texto completo en Investigación")
            .on_click(cx.listener(move |s, _, w, cx| s.open(id, w, cx)));
        v_flex()
            .flex_none()
            .w_full()
            .max_w(rems(44.))
            .px(rems(if compact { 1.15 } else { 2.55 }))
            .py(rems(if compact { 1.25 } else { 2.25 }))
            .gap(rems(if compact { 1.2 } else { 1.8 }))
            .child(
                h_flex()
                    .w_full()
                    .gap_4()
                    .child(monogram(&n.title, c, true, cx))
                    .child(
                        v_flex()
                            .gap_1()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(tiny())
                                    .text_color(color)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(kind(c).to_uppercase()),
                            )
                            .child(
                                div()
                                    .id("profile-name")
                                    .test_support()
                                    .role(Role::Label)
                                    .aria_label(n.title.clone())
                                    .font_family(theme::PROSE)
                                    .text_size(rems(if compact { 1.48 } else { 2.2 }))
                                    .line_height(rems(if compact { 1.78 } else { 2.7 }))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .line_clamp(3)
                                    .child(n.title.clone()),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .truncate()
                                    .text_color(t.muted_foreground)
                                    .child(tag),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("profile-edit")
                            .outline()
                            .icon(icon("pencil"))
                            .label("Editar perfil")
                            .on_click(cx.listener(move |s, _, w, cx| s.edit(Some(id), w, cx))),
                    )
                    .child(dossier)
                    .child(div().flex_1())
                    .child(
                        tool("profile-detach", "unlink", "Quitar del Atlas…")
                            .on_click(cx.listener(move |s, _, w, cx| s.detach(id, w, cx))),
                    ),
            )
            .child(div().w_full().h_px().bg(t.border))
            .child(prose(
                intro,
                &n.details.synopsis,
                "Edita el perfil para escribir una descripción.",
            ))
            .child(prose(
                conflict,
                &n.details.notes,
                "Añade aquí tus notas privadas.",
            ))
            .child(self.overlaps(id, cx))
            .into_any_element()
    }
    pub(super) fn page(&self, width: f32, narrow: bool, cx: &Context<Self>) -> AnyElement {
        let p = self.book.read(cx).project();
        let t = cx.theme();
        let wide = width >= 66.;
        let Some((n, profile)) = self.current.and_then(|id| p.node(id).zip(p.profile(id))) else {
            let empty = p.visible_profiles().next().is_none();
            return v_flex().flex_1().min_w_0().h_full().justify_center().items_center().gap_3().px_4()
                .child(icon("compass").size_10().text_color(t.primary))
                .child(div().font_family(theme::PROSE).text_2xl().text_center().child(if empty{"El mundo de tu historia"}else{"Sin coincidencias"}))
                .child(div().text_sm().text_color(t.muted_foreground).text_center().max_w(rems(25.))
                    .child(if empty{"Da vida a tus personajes, lugares y tramas. Puedes empezar con un texto de Investigación y vincularlo a las escenas donde aparece."}else{"Prueba con otro nombre o quita el filtro de escena."}))
                .when(empty,|v|v.child(Button::new("first-profile").primary().label("Crear el primer perfil")
                    .on_click(cx.listener(|s,_,w,cx|s.edit(None,w,cx)))))
                .into_any_element();
        };
        let id = n.id;
        let compact = width < 51. || (66.0..72.0).contains(&width);
        h_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .items_stretch()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .items_center()
                    .id(("portrait", id.get()))
                    .overflow_y_scrollbar()
                    .when(narrow, |v| {
                        v.child(
                            h_flex().w_full().px_3().pt_2().flex_none().child(
                                Button::new("atlas-back")
                                    .ghost()
                                    .small()
                                    .icon(icon("chevron-left"))
                                    .label("Perfiles")
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.detail = false;
                                        cx.notify();
                                    })),
                            ),
                        )
                    })
                    .child(self.portrait(n, profile.category(), compact, cx))
                    .when(!wide, |v| v.child(self.appearances(id, false, cx))),
            )
            .when(wide, |v| v.child(self.appearances(id, true, cx)))
            .into_any_element()
    }
}
