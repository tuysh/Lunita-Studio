use super::*;
use gpui_kit::component::{
    checkbox::Checkbox,
    dialog::{DialogAction, DialogClose, DialogFooter},
    input::{Textarea, TextareaState},
};
mod picker;

struct Form {
    owner: WeakEntity<Atlas>,
    id: Option<Id>,
    group: Category,
    title: Entity<InputState>,
    tag: Entity<InputState>,
    summary: Entity<TextareaState>,
    notes: Entity<TextareaState>,
    scene: Option<(Id, String)>,
    link: bool,
    error: Option<String>,
}

impl Atlas {
    pub(super) fn edit(&self, id: Option<Id>, w: &mut Window, cx: &mut Context<Self>) {
        let p = self.book.read(cx).project();
        let active = id.and_then(|key| p.profile(key));
        let category = active.map(|r| r.category()).unwrap_or(self.group);
        let source = id.and_then(|key| p.node(key));
        let name = source.map(|n| n.title.clone()).unwrap_or_default();
        let fields = source.map(|n| n.details.clone()).unwrap_or_default();
        let scene = self
            .scene
            .and_then(|id| p.node(id))
            .filter(|n| active.is_none_or(|r| !r.scenes().contains(&n.id)))
            .map(|n| (n.id, n.title.clone()));
        let caption = if active.is_some() {
            "Editar perfil"
        } else if source.is_some() {
            "Añadir al Atlas"
        } else {
            "Nuevo perfil"
        };
        let owner = cx.weak_entity();
        let form = cx.new(|cx| Form {
            id,
            group: category,
            owner,
            scene,
            link: false,
            error: None,
            title: cx.new(|cx| {
                InputState::new(w, cx)
                    .placeholder("Nombre")
                    .default_value(name)
            }),
            tag: cx.new(|cx| {
                InputState::new(w, cx)
                    .placeholder("Etiqueta opcional")
                    .default_value(fields.label)
            }),
            summary: cx.new(|cx| {
                TextareaState::new(w, cx)
                    .rows(3)
                    .placeholder("Una breve descripción…")
                    .default_value(fields.synopsis)
            }),
            notes: cx.new(|cx| {
                TextareaState::new(w, cx)
                    .rows(3)
                    .placeholder("Notas privadas…")
                    .default_value(fields.notes)
            }),
        });
        let focus = form.read(cx).title.clone();
        w.open_dialog(cx, move |d, w, _| {
            let save = form.clone();
            d.title(caption)
                .centered()
                .overlay_closable(false)
                .w((w.rem_size() * 38.).min(w.viewport_size().width * 0.94))
                .child(form.clone())
                .footer(
                    DialogFooter::new()
                        .h(rems(2.))
                        .flex_none()
                        .justify_end()
                        .child(div().w(rems(6.)).h_full().flex_none().child(
                            DialogClose::new().trigger(|b| b.outline().w_full().label("Cancelar")),
                        ))
                        .child(
                            div().w(rems(8.8)).h_full().flex_none().child(
                                DialogAction::new().child(
                                    Button::new("profile-save")
                                        .primary()
                                        .w_full()
                                        .label("Guardar perfil"),
                                ),
                            ),
                        ),
                )
                .on_ok(move |_, w, cx| save.update(cx, |s, cx| s.save(w, cx)))
        });
        w.on_next_frame(move |w, cx| focus.update(cx, |f, cx| f.focus(w, cx)));
    }
    pub(super) fn detach(&self, id: Id, w: &mut Window, cx: &mut Context<Self>) {
        let Some(n) = self.book.read(cx).project().node(id) else {
            return;
        };
        let title = n.title.clone();
        let owner = cx.weak_entity();
        let warning = format!(
            "Se quitará «{title}» del Atlas junto con sus vínculos a escenas. El documento, sus notas y sus instantáneas seguirán en Investigación."
        );
        w.open_dialog(cx, move |d, w, _| {
            let owner = owner.clone();
            d.title("Quitar del Atlas")
                .centered()
                .w((w.rem_size() * 30.).min(w.viewport_size().width * 0.94))
                .child(div().text_sm().child(warning.clone()))
                .footer(
                    DialogFooter::new()
                        .h(rems(2.))
                        .justify_end()
                        .child(div().w(rems(6.)).h_full().flex_none().child(
                            DialogClose::new().trigger(|b| b.outline().w_full().label("Cancelar")),
                        ))
                        .child(
                            Button::new("detach-confirm")
                                .danger()
                                .label("Quitar del Atlas")
                                .on_click(move |_, w, cx| {
                                    _ = owner.update(cx, |s, cx| {
                                        let result =
                                            s.change(None, w, cx, |b| b.classify(id, None));
                                        s.error = result.err().map(|e| e.to_string());
                                        s.detail = false;
                                        s.rebuild(cx);
                                    });
                                    w.close_dialog(cx);
                                }),
                        ),
                )
                .on_ok(|_, _, _| false)
        });
    }
}

impl Form {
    fn save(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        let title = self.title.read(cx).value();
        if title.trim().is_empty() {
            self.error = Some("Escribe un nombre para el perfil.".into());
            self.title.update(cx, |f, cx| f.focus(w, cx));
            cx.notify();
            return false;
        }
        let tag = self.tag.read(cx).value().trim().to_owned();
        let summary = self.summary.read(cx).value().to_string();
        let notes = self.notes.read(cx).value().to_string();
        let result = self
            .owner
            .update(cx, |s, cx| -> Result<()> {
                let id = s.change(self.id, w, cx, |b| {
                    let id = if let Some(id) = self.id {
                        if !b.project().is_reference(id) {
                            return Err(lunita_domain::TreeError::Reference.into());
                        }
                        b.rename(id, &title)?;
                        b.classify(id, Some(self.group))?;
                        id
                    } else {
                        b.create_profile(self.group, &title)?
                    };
                    b.metadata(id, |d| {
                        d.label = tag;
                        d.synopsis = summary;
                        d.notes = notes;
                    })?;
                    if self.link
                        && let Some((scene, _)) = &self.scene
                        && b.project().is_scene(*scene)
                    {
                        b.link_scene(id, *scene, true)?;
                    }
                    Ok(id)
                })?;
                s.error = None;
                s.related = false;
                s.query.update(cx, |q, cx| q.set_value("", w, cx));
                s.rebuild(cx);
                s.choose(id, w, cx);
                Ok(())
            })
            .unwrap_or(Err(Failure::Disconnected));
        self.error = result.err().map(|e| e.to_string());
        cx.notify();
        self.error.is_none()
    }
}
impl Render for Form {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let [role, summary, notes] = fields(self.group);
        let t = cx.theme();
        let small = w.viewport_size().width / w.rem_size() < 31.;
        let short = w.viewport_size().height / w.rem_size() < 32.;
        let label = |text: &'static str| {
            div()
                .text_size(tiny())
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.muted_foreground)
                .child(text)
        };
        let mut categories = h_flex().gap_1().w_full();
        for (i, c) in Category::ALL.into_iter().enumerate() {
            categories = categories.child(
                Button::new(("profile-kind", i))
                    .outline()
                    .selected(self.group == c)
                    .when(!small, |b| b.icon(icon(symbol(c))))
                    .when(small, |b| b.small())
                    .label(kind(c))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.group = c;
                        cx.notify();
                    })),
            );
        }
        let multiline = |input: &Entity<TextareaState>, caption| {
            v_flex()
                .gap_1()
                .w_full()
                .flex_none()
                .child(label(caption))
                .child(
                    Textarea::new(input)
                        .aria_label(caption)
                        .text_sm()
                        .h(rems(if short { 3.7 } else { 5.6 })),
                )
        };
        let hint = "El perfil comparte nombre, etiqueta, sinopsis y notas con el documento de Investigación.";
        v_flex()
            .w_full()
            .gap_3()
            .flex_none()
            .child(categories)
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .flex_none()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(label("Nombre"))
                            .child(Input::new(&self.title).aria_label("Nombre del perfil")),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(label(role))
                            .child(Input::new(&self.tag).aria_label(role)),
                    ),
            )
            .child(multiline(&self.summary, summary))
            .child(multiline(&self.notes, notes))
            .when_some(self.scene.as_ref(), |v, (_, name)| {
                v.child(
                    Checkbox::new("link-current")
                        .label(format!("Vincular a «{name}»"))
                        .checked(self.link)
                        .on_change(cx.listener(|s, value: &bool, _, cx| {
                            s.link = *value;
                            cx.notify();
                        })),
                )
            })
            .child(
                div()
                    .text_size(tiny())
                    .text_color(t.muted_foreground)
                    .child(hint),
            )
            .when_some(self.error.clone(), |v, msg| {
                v.child(div().text_sm().text_color(t.danger).child(msg))
            })
    }
}
