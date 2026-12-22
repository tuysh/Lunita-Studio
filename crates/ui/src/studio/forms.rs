//! Small forms share the native dialog's focus scope and cancellation behavior.
use super::Studio;
use crate::widgets::number;
use gpui_kit::{
    App, Role, TestSupportExt as _, Window,
    component::{
        ActiveTheme, WindowExt,
        button::{Button, ButtonVariants},
        dialog::{DialogAction, DialogClose, DialogFooter},
        input::{Input, InputState},
    },
    div,
    prelude::*,
};
use lunita_application::{Failure, Result};
use lunita_domain::{Id, Kind};

#[derive(Clone, Copy)]
pub(super) enum Field {
    Add(Id, Kind),
    Rename(Id),
    ProjectName,
    BookGoal,
    Goal(Id),
    Tag(Id),
    Snapshot(Id),
}

impl Studio {
    pub(super) fn prompt(&self, field: Field, w: &mut Window, cx: &mut Context<Self>) {
        let state = self.book.read(cx);
        let p = state.project();
        let (title, initial, submit) = match field {
            Field::Add(_, Kind::Folder) => ("Nueva carpeta", String::new(), "Crear carpeta"),
            Field::Add(parent, Kind::Text) if p.root(parent) == Some(Id::RESEARCH) => {
                ("Nuevo documento", String::new(), "Crear documento")
            }
            Field::Add(_, Kind::Text) => ("Nueva escena", String::new(), "Crear escena"),
            Field::Rename(id) => (
                "Cambiar título",
                p.node(id).unwrap().title.clone(),
                "Renombrar",
            ),
            Field::ProjectName => ("Nombre del proyecto", p.title().to_owned(), "Renombrar"),
            Field::BookGoal => ("Meta del manuscrito", number(p.goal() as usize), "Guardar"),
            Field::Goal(id) => (
                if p.node(id).unwrap().is_folder() {
                    "Meta de la carpeta"
                } else {
                    "Meta de la escena"
                },
                number(p.node(id).unwrap().details.goal as usize),
                "Guardar",
            ),
            Field::Tag(id) => (
                "Etiqueta",
                p.node(id).unwrap().details.label.clone(),
                "Guardar",
            ),
            Field::Snapshot(_) => (
                "Nueva instantánea",
                "Antes de revisar".to_owned(),
                "Crear instantánea",
            ),
        };
        let numeric = matches!(field, Field::BookGoal | Field::Goal(_));
        let label = if matches!(field, Field::Goal(id) if p.node(id).is_some_and(|n| n.is_folder()))
        {
            "Escribe una meta para toda la carpeta o deja 0 para sumar las metas de su contenido."
        } else if numeric {
            "Palabras · 0 desactiva la meta"
        } else if matches!(field, Field::Tag(_)) {
            "Deja el campo vacío para quitar la etiqueta"
        } else {
            "Nombre"
        };
        let owner = cx.weak_entity();
        prompt(w, cx, title, label, initial, submit, move |value, w, cx| {
            owner
                .update(cx, |s, cx| s.apply_field(field, value, w, cx))
                .map_err(|_| Failure::Disconnected)?
        });
    }

    fn apply_field(
        &mut self,
        field: Field,
        value: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let value = value.trim();
        let count = || {
            value
                .replace([' ', '\u{202f}', '\u{a0}'], "")
                .parse::<u32>()
                .map_err(|_| Failure::Message("Escribe un número entero de palabras.".into()))
        };
        if value.is_empty() && !matches!(field, Field::Tag(_) | Field::Goal(_) | Field::BookGoal) {
            return Err(Failure::Message("Escribe un nombre para continuar.".into()));
        }
        let mut select = None;
        self.book.update(cx, |book, _| -> Result<()> {
            match field {
                Field::Add(parent, kind) => {
                    select = Some(book.add(parent, kind, value)?);
                }
                Field::Rename(id) => book.rename(id, value)?,
                Field::ProjectName => book.title(value)?,
                Field::BookGoal => book.goal(count()?),
                Field::Goal(id) => {
                    let goal = count()?;
                    book.metadata(id, |d| d.goal = goal)?;
                }
                Field::Tag(id) => book.metadata(id, |d| d.label = value.into())?,
                Field::Snapshot(id) => book.snapshot(id, value)?,
            }
            Ok(())
        })?;
        match field {
            Field::ProjectName => w.set_window_title(&format!("{value} · Lunita Studio")),
            Field::Snapshot(_) => self.save(w, cx),
            Field::Rename(id) if self.book.read(cx).selected() == id => {
                self.editor.update(cx, |editor, cx| editor.show(id, cx));
            }
            _ => (),
        }
        if let Some(id) = select {
            self.select(id, w, cx);
        }
        self.changed(w, cx);
        Ok(())
    }

    pub(super) fn confirm_purge(&self, id: Id, w: &mut Window, cx: &mut Context<Self>) {
        let b = self.book.read(cx);
        let counts = b.purge_counts(id);
        if counts.items == 0 {
            return;
        }
        let book = self.book.clone();
        let revision = b.tree_revision();
        let (title, accept) = if id == Id::TRASH {
            ("¿Vaciar la papelera?".to_owned(), "Vaciar papelera")
        } else {
            (
                format!("¿Eliminar «{}»?", b.project().node(id).unwrap().title),
                "Eliminar",
            )
        };
        let mut parts = vec![super::trash::items(counts.items)];
        for (n, one, many) in [
            (counts.snapshots, "instantánea", "instantáneas"),
            (counts.comments, "comentario", "comentarios"),
            (counts.links, "vínculo del Atlas", "vínculos del Atlas"),
        ] {
            if n > 0 {
                parts.push(format!("{} {}", number(n), if n == 1 { one } else { many }));
            }
        }
        let verb = if counts.items == 1 && parts.len() == 1 {
            "Se eliminará"
        } else {
            "Se eliminarán"
        };
        let mut detail = parts.pop().unwrap();
        if !parts.is_empty() {
            detail = format!("{} y {detail}", parts.join(", "));
        }
        let warning = format!("{verb} definitivamente {detail}. Esta acción no se puede deshacer.");
        let handle = cx.weak_entity();
        w.open_dialog(cx, move |dialog, w, cx| {
            let handle = handle.clone();
            let book = book.clone();
            let area = crate::widgets::content_size(w);
            let small = area.width / w.rem_size() < 27.;
            dialog
                .centered()
                .w((w.rem_size() * 29.).min(area.width * 0.94))
                .title(div().pr_6().truncate().child(title.clone()))
                .child(
                    div()
                        .id("purge-warning")
                        .role(Role::Label)
                        .aria_label(warning.clone())
                        .test_support()
                        .text_sm()
                        .text_color(cx.theme().foreground)
                        .child(warning.clone()),
                )
                .footer(
                    gpui_kit::component::h_flex()
                        .justify_end()
                        .gap_2()
                        .w_full()
                        .child(
                            Button::new("cancel-purge")
                                .outline()
                                .label("Cancelar")
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                        )
                        .child(
                            Button::new("confirm-purge")
                                .danger()
                                .label(if small && id == Id::TRASH {
                                    "Vaciar"
                                } else {
                                    accept
                                })
                                .accessibility_label(accept)
                                .on_click(move |_, w, cx| {
                                    w.close_dialog(cx);
                                    _ = handle.update(cx, |s, cx| {
                                        if s.book == book
                                            && book.read(cx).tree_revision() == revision
                                        {
                                            s.purge(id, w, cx);
                                        }
                                    });
                                }),
                        ),
                )
                // Enter on the dialog itself must not confirm an irreversible action.
                .on_ok(|_, _, _| false)
        });
    }
}

pub(super) fn prompt(
    w: &mut Window,
    cx: &mut App,
    title: &'static str,
    label: &'static str,
    initial: String,
    submit: &'static str,
    accept: impl Fn(&str, &mut Window, &mut App) -> Result<()> + 'static,
) {
    let input = cx.new(|cx| InputState::new(w, cx).default_value(initial));
    let focus = input.clone();
    let error = cx.new(|_| None::<String>);
    let accept = std::rc::Rc::new(accept);
    w.open_dialog(cx, move |dialog, w, cx| {
        let value = input.clone();
        let issue = error.clone();
        let on_submit = std::rc::Rc::clone(&accept);
        dialog
            .title(title)
            .centered()
            .w((w.rem_size() * 28.).min(w.viewport_size().width * 0.9))
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(label),
            )
            .child(Input::new(&input).aria_label(label))
            .when_some(error.read(cx).clone(), |d, err| {
                d.child(div().text_sm().text_color(cx.theme().danger).child(err))
            })
            .footer(
                DialogFooter::new()
                    .child(DialogClose::new().trigger(|b| b.outline().label("Cancelar")))
                    .child(
                        DialogAction::new().child(Button::new("accept").primary().label(submit)),
                    ),
            )
            .on_ok(move |_, w, cx| {
                let text = value.read(cx).value();
                if let Err(e) = on_submit(&text, w, cx) {
                    issue.update(cx, |error, cx| {
                        *error = Some(e.to_string());
                        cx.notify();
                    });
                    w.refresh();
                    return false;
                }
                true
            })
    });
    w.on_next_frame(move |w, cx| {
        focus.update(cx, |f, cx| {
            f.focus(w, cx);
            f.select_all(w, cx);
        })
    });
}
