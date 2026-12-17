use super::*;
struct Picker {
    atlas: WeakEntity<Atlas>,
    book: Entity<Workspace>,
    profile: Option<Id>,
    source: Vec<Id>,
    filter: Entity<InputState>,
    scroll: UniformListScrollHandle,
    _changes: Subscription,
}

impl Atlas {
    pub(in super::super) fn attach(&self, w: &mut Window, cx: &mut Context<Self>) {
        self.picker(None, w, cx);
    }
    pub(in super::super) fn pick_links(&self, id: Id, w: &mut Window, cx: &mut Context<Self>) {
        self.picker(Some(id), w, cx);
    }
    fn picker(&self, profile: Option<Id>, w: &mut Window, cx: &mut Context<Self>) {
        let atlas = cx.weak_entity();
        let p = self.book.read(cx).project();
        let (source, title, hint) = if let Some(id) = profile {
            let Some(item) = p.node(id) else {
                return;
            };
            (
                self.scenes.clone(),
                format!("Escenas de {}", item.title),
                "Buscar una escena…",
            )
        } else {
            let docs = p
                .subtree(Id::RESEARCH)
                .into_iter()
                .filter(|&id| p.is_reference(id) && p.profile(id).is_none())
                .collect();
            (docs, "Desde Investigación".into(), "Buscar un documento…")
        };
        let picker = cx.new(|cx: &mut Context<Picker>| {
            let filter = cx.new(|cx| InputState::new(w, cx).placeholder(hint));
            let changes = cx.subscribe(&filter, |s, _, ev, cx| {
                if matches!(ev, InputEvent::Change) {
                    s.scroll = UniformListScrollHandle::new();
                    cx.notify();
                }
            });
            Picker {
                atlas,
                book: self.book.clone(),
                profile,
                source,
                filter,
                scroll: UniformListScrollHandle::new(),
                _changes: changes,
            }
        });
        w.open_dialog(cx, move |d, w, _| {
            d.centered()
                .title(div().truncate().child(title.clone()))
                .w((w.rem_size() * 34.).min(w.viewport_size().width * 0.94))
                .child(picker.clone())
                .footer(DialogFooter::new().child(DialogClose::new().trigger(|b| {
                    b.outline().label(if profile.is_some() {
                        "Listo"
                    } else {
                        "Cancelar"
                    })
                })))
        });
    }
}

impl Picker {
    fn row(&self, id: Id, owner: WeakEntity<Self>, cx: &App) -> AnyElement {
        let t = cx.theme();
        let b = self.book.read(cx);
        let p = b.project();
        let Some(n) = p.node(id) else {
            return div().into_any_element();
        };
        let section = n
            .parent
            .and_then(|id| p.node(id))
            .map(|n| n.title.clone())
            .unwrap_or_default();
        let label = n.title.clone();
        let mut row = h_flex()
            .w_full()
            .h(rems(3.48))
            .px_3()
            .gap_3()
            .border_b_1()
            .border_color(t.border)
            .child(
                v_flex()
                    .min_w_0()
                    .flex_1()
                    .child(div().text_sm().truncate().child(label.clone()))
                    .child(
                        div()
                            .text_size(tiny())
                            .truncate()
                            .text_color(t.muted_foreground)
                            .child(section),
                    ),
            );
        if let Some(profile) = self.profile {
            let linked = p.profile(profile).is_some_and(|p| p.scenes().contains(&id));
            let action = if linked { "Desvincular" } else { "Vincular" };
            row = row.child(
                Button::new(("link-scene", id.get()))
                    .small()
                    .outline()
                    .selected(linked)
                    .icon(icon(if linked { "check" } else { "plus" }))
                    .label(if linked { "Vinculada" } else { "Vincular" })
                    .tooltip(format!("{action} · {label}"))
                    .accessibility_label(format!("{action} · {label}"))
                    .on_click(move |_, w, cx| {
                        _ = owner.update(cx, |picker, cx| {
                            _ = picker
                                .atlas
                                .update(cx, |s, cx| s.link(profile, id, !linked, w, cx));
                            cx.notify();
                        });
                    }),
            );
        } else {
            let atlas = self.atlas.clone();
            row = row.child(
                Button::new(("attach", id.get()))
                    .small()
                    .outline()
                    .label("Elegir")
                    .accessibility_label(format!("Elegir {label}"))
                    .on_click(move |_, w, cx| {
                        let atlas = atlas.clone();
                        w.close_dialog(cx);
                        w.on_next_frame(move |w, cx| {
                            _ = atlas.update(cx, |s, cx| s.edit(Some(id), w, cx));
                        });
                    }),
            );
        }
        row.into_any_element()
    }
}
impl Render for Picker {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let needle = self.filter.read(cx).value().trim().to_lowercase();
        let p = self.book.read(cx).project();
        let items: Vec<_> = self
            .source
            .iter()
            .copied()
            .filter(|&id| {
                p.node(id).is_some_and(|n| {
                    needle.is_empty()
                        || n.title.to_lowercase().contains(&needle)
                        || n.parent
                            .and_then(|parent| p.node(parent))
                            .is_some_and(|n| n.title.to_lowercase().contains(&needle))
                })
            })
            .collect();
        let count = items.len();
        let owner = cx.entity();
        let t = cx.theme();
        let hint = if self.profile.is_some() {
            "Los cambios se guardan al pulsar cada botón."
        } else {
            "Elige un texto de Investigación para convertirlo en perfil."
        };
        let empty = if !needle.is_empty() {
            "No se encontraron coincidencias."
        } else if self.profile.is_some() {
            "Aún no hay escenas en el manuscrito."
        } else {
            "No quedan documentos sin clasificar en Investigación."
        };
        let height = (w.viewport_size().height / w.rem_size() - 16.)
            .clamp(3.5, 22.)
            .min(3.48 * count as f32 + 0.12);
        v_flex()
            .w_full()
            .gap_3()
            .flex_none()
            .child(div().text_sm().text_color(t.muted_foreground).child(hint))
            .child(
                Input::new(&self.filter)
                    .cleanable(true)
                    .prefix(icon("search"))
                    .aria_label("Filtrar documentos"),
            )
            .when(count == 0, |v| v.child(div().py_4().text_sm().child(empty)))
            .when(count != 0, |v| {
                v.child(
                    div()
                        .w_full()
                        .flex_none()
                        .h(rems(height))
                        .rounded_lg()
                        .border_1()
                        .border_color(t.border)
                        .overflow_hidden()
                        .child(
                            uniform_list("atlas-picker", count, move |range, _, cx| {
                                let picker = owner.read(cx);
                                range
                                    .filter_map(|i| {
                                        items
                                            .get(i)
                                            .map(|&id| picker.row(id, owner.downgrade(), cx))
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .size_full()
                            .track_scroll(&self.scroll),
                        ),
                )
            })
    }
}
