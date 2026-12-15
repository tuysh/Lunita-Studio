//! Shared by the inline Home flow and the dialog above a current project.
use crate::{studio::files::Request, theme, widgets::*};
use gpui_kit::{
    App, Entity, FontWeight, PathPromptOptions, Subscription, Window,
    component::{
        ActiveTheme, Disableable, Selectable, Sizable, WindowExt,
        button::{Button, ButtonVariants},
        h_flex,
        input::{Input, InputEvent, InputState},
        v_flex,
    },
    div,
    prelude::*,
    rems,
};
use lunita_application::{Failure, Result};
use lunita_domain::Template;
use std::path::PathBuf;

type Submit = Box<dyn Fn(Request, &mut Window, &mut App) -> Result<()>>;
type Cancel = Box<dyn Fn(&mut Window, &mut App)>;

pub(crate) struct NewStory {
    title: Entity<InputState>,
    folder: Entity<InputState>,
    template: Template,
    issue: Option<String>,
    submit: Submit,
    cancel: Cancel,
    busy: bool,
    inline: bool,
    _hooks: Vec<Subscription>,
}

fn file_name(title: &str) -> Result<String> {
    let title = title.trim();
    if title.is_empty() {
        return Err(Failure::Message(
            "Escribe un título para tu historia.".into(),
        ));
    }
    let clean = title.replace(['/', '\\', '\n', '\r', '\0'], "-");
    let clean = clean.trim_start_matches('.').trim();
    if clean.is_empty() {
        return Err(Failure::Message(
            "Elige un título con letras o números.".into(),
        ));
    }
    let mut file = clean.to_owned();
    if !file.to_ascii_lowercase().ends_with(".lun") {
        file.push_str(".lun");
    }
    if file.len() > 255 {
        return Err(Failure::Message(
            "El título es demasiado largo para el nombre del archivo.".into(),
        ));
    }
    Ok(file)
}

impl NewStory {
    pub(super) fn new(
        dir: PathBuf,
        inline: bool,
        submit: Submit,
        cancel: Cancel,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let title = cx.new(|cx| InputState::new(w, cx).placeholder("Título de tu historia"));
        let folder = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("Carpeta de destino")
                .default_value(dir.display().to_string())
        });
        let hooks = [&title, &folder]
            .into_iter()
            .map(|input| {
                cx.subscribe_in(input, w, move |s, _, ev, w, cx| match ev {
                    InputEvent::Change => {
                        s.issue = None;
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } if s.inline => s.create(w, cx),
                    _ => (),
                })
            })
            .collect();
        let focus = title.clone();
        if inline {
            focus.update(cx, |f, cx| f.focus(w, cx));
        } else {
            w.on_next_frame(move |w, cx| focus.update(cx, |f, cx| f.focus(w, cx)));
        }
        Self {
            title,
            folder,
            template: Template::Blank,
            issue: None,
            submit,
            cancel,
            inline,
            busy: false,
            _hooks: hooks,
        }
    }

    pub(crate) fn modal(
        dir: PathBuf,
        w: &mut Window,
        cx: &mut App,
        submit: impl Fn(Request, &mut Window, &mut App) -> Result<()> + 'static,
    ) {
        let form = cx.new(|cx| {
            Self::new(
                dir,
                false,
                Box::new(move |req, w, cx| {
                    submit(req, w, cx)?;
                    w.close_dialog(cx);
                    Ok(())
                }),
                Box::new(|w, cx| w.close_dialog(cx)),
                w,
                cx,
            )
        });
        w.open_dialog(cx, move |d, w, _| {
            let form = form.clone();
            d.centered()
                .title("Nueva historia")
                .w((w.rem_size() * 34.).min(w.viewport_size().width * 0.94))
                .child(form.clone())
                .on_ok(move |_, w, cx| {
                    form.update(cx, |s, cx| s.create(w, cx));
                    false
                })
        });
    }

    fn browse(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let selection = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Elegir carpeta".into()),
        });
        cx.spawn_in(w, async move |this,cx|{
            let reply = selection.await;
            _=this.update_in(cx, |s,w,cx|{
                match reply {
                    Ok(Ok(Some(paths))) => if let Some(dir) = paths.first() {
                        s.folder.update(cx, |input,cx| input.set_value(dir.display().to_string(),w,cx));
                    },
                    Ok(Ok(None)) => (),
                    _ => s.issue = Some("El selector del sistema no está disponible. Puedes pegar la ruta de la carpeta.".into()),
                }
                cx.notify();
            });
        }).detach();
    }

    pub(super) fn failed(&mut self, message: String, cx: &mut Context<Self>) {
        self.busy = false;
        self.issue = Some(message);
        cx.notify();
    }

    fn request(&self, cx: &App) -> Result<Request> {
        let title = self.title.read(cx).value().trim().to_owned();
        let file = file_name(&title)?;
        let folder = self.folder.read(cx).value();
        let dir = PathBuf::from(folder.trim());
        if !dir.is_absolute() {
            return Err(Failure::Message(
                "Indica la ruta completa de una carpeta.".into(),
            ));
        }
        Ok(Request::story(dir.join(file), title, self.template))
    }

    fn create(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        match self.request(cx).and_then(|r| (self.submit)(r, w, cx)) {
            Err(e) => self.failed(e.to_string(), cx),
            Ok(()) => {
                self.busy = true;
                cx.notify();
            }
        }
    }
}

impl Render for NewStory {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme();
        let height = w.viewport_size().height / w.rem_size();
        let short = height < 31.;
        let compact = !self.inline || height < 39.;
        let narrow = w.viewport_size().width / w.rem_size() < 29.;
        let gap = if short {
            0.55
        } else if compact {
            0.95
        } else {
            1.6
        };
        let file = file_name(&self.title.read(cx).value())
            .unwrap_or_else(|_| "Proyecto de Lunita · .lun".into());
        let hint = match self.template {
            Template::Blank => "Una página en blanco para empezar a escribir.",
            Template::Novel => "Una primera parte y carpetas para personajes y lugares.",
            Template::Story => "Tres escenas para el inicio, el nudo y el desenlace.",
        };
        let label =
            |text: &'static str| div().text_sm().font_weight(FontWeight::MEDIUM).child(text);
        let input = |field: &Entity<InputState>, name| {
            Input::new(field)
                .aria_label(name)
                .disabled(self.busy)
                .when(!compact, |e| e.large())
        };
        let choices = [
            (Template::Blank, "En blanco", "file"),
            (Template::Novel, "Novela", "book-open"),
            (Template::Story, "Relato", "feather"),
        ];
        v_flex()
            .w_full()
            .flex_none()
            .gap(rems(gap))
            .when(self.inline, |d| {
                d.child(
                    div()
                        .mt(rems(if short {
                            0.25
                        } else if compact {
                            0.75
                        } else {
                            2.35
                        }))
                        .font_family(theme::PROSE)
                        .text_size(rems(if compact { 1.85 } else { 2.45 }))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Nueva historia"),
                )
            })
            .child(
                v_flex()
                    .gap(rems(if short { 0.3 } else { 0.5 }))
                    .child(label("Título"))
                    .child(input(&self.title, "Título de la historia")),
            )
            .child(
                v_flex()
                    .gap(rems(if short { 0.3 } else { 0.5 }))
                    .child(label("Estructura inicial"))
                    .child(
                        h_flex()
                            .gap_2()
                            .children(choices.into_iter().enumerate().map(
                                |(ix, (kind, title, symbol))| {
                                    let selected = self.template == kind;
                                    Button::new(("template", ix))
                                        .outline()
                                        .selected(selected)
                                        .when(selected, |b| {
                                            b.bg(t.sidebar_accent).border_color(t.primary)
                                        })
                                        .accessibility_label(title)
                                        .disabled(self.busy)
                                        .flex_1()
                                        .min_w_0()
                                        .h(rems(if short {
                                            2.5
                                        } else if compact {
                                            2.9
                                        } else {
                                            4.8
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .gap_2()
                                                .when(!compact, |d| d.flex_col())
                                                .when(!narrow, |d| {
                                                    d.child(icon(symbol).size_5().text_color(
                                                        if selected {
                                                            t.primary
                                                        } else {
                                                            t.muted_foreground
                                                        },
                                                    ))
                                                })
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .when(selected, |v| {
                                                            v.text_color(
                                                                t.sidebar_accent_foreground,
                                                            )
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                        })
                                                        .child(title),
                                                ),
                                        )
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.template = kind;
                                            cx.notify();
                                        }))
                                },
                            )),
                    )
                    .child(div().text_sm().text_color(t.muted_foreground).child(hint)),
            )
            .child(
                v_flex()
                    .gap(rems(if short { 0.3 } else { 0.5 }))
                    .child(label("Guardar en"))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(input(&self.folder, "Carpeta de destino")),
                            )
                            .child(
                                tool("browse-folder", "folder-open", "Elegir carpeta")
                                    .outline()
                                    .when(!compact, |b| b.large())
                                    .disabled(self.busy)
                                    .on_click(cx.listener(|s, _, w, cx| s.browse(w, cx))),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_1p5()
                            .text_color(t.muted_foreground)
                            .child(icon("file-text").size_3p5())
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(rems(0.81))
                                    .truncate()
                                    .child(file),
                            ),
                    ),
            )
            .when_some(self.issue.clone(), |v, e| {
                v.child(div().text_sm().text_color(t.danger).child(e))
            })
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .when(!short, |row| row.mt_2())
                    .child(
                        Button::new("story-back")
                            .ghost()
                            .px_0()
                            .label("Cancelar")
                            .disabled(self.busy)
                            .on_click(cx.listener(|s, _, w, cx| (s.cancel)(w, cx))),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("create-story")
                            .primary()
                            .disabled(self.busy)
                            .when(!compact, |b| b.large().h(rems(2.85)).px_5())
                            .label(if self.busy {
                                "Creando…"
                            } else {
                                "Crear historia"
                            })
                            .child(icon("arrow-right"))
                            .on_click(cx.listener(|s, _, w, cx| s.create(w, cx))),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn titles_cannot_change_the_selected_directory() {
        assert_eq!(file_name("  El río  ").unwrap(), "El río.lun");
        assert_eq!(file_name("Mi obra.LUN").unwrap(), "Mi obra.LUN");
        assert_eq!(file_name("../mi/obra").unwrap(), "-mi-obra.lun");
        assert!(file_name("..").is_err());
        assert!(file_name(" ").is_err());
        assert!(file_name(&"🪶".repeat(65)).is_err());
    }
}
