//! File commands use a typed path as well as the desktop portal. Keep the
//! current window editable while the application port prepares another book.
mod publication;
use super::{Studio, forms::Field};
use crate::widgets::*;
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, PathPromptOptions, Role, TestSupportExt as _, Window,
    component::{
        ActiveTheme, Disableable, Sizable, WindowExt,
        button::{Button, ButtonVariants},
        dialog::{DialogAction, DialogClose, DialogFooter},
        h_flex,
        input::{Input, InputState},
        menu::{DropdownMenu, PopupMenu, PopupMenuItem},
        v_flex,
    },
    div,
    prelude::*,
    rems,
};
use lunita_application::Opened;
use lunita_application::{Edition, Failure, Output, Result, SaveState};
use std::{
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Operation {
    Open,
    New,
    Import,
    Copy,
    Compile,
}
impl Operation {
    fn labels(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::New => unreachable!("creation owns its form"),
            Self::Open => (
                "Abrir historia",
                "Selecciona un proyecto de Lunita Studio (.lun).",
                "Abrir",
            ),
            Self::Copy => (
                "Guardar una copia",
                "Se conservarán el texto, las notas y las instantáneas. Seguirás editando el original.",
                "Guardar copia",
            ),
            Self::Import => (
                "Importar manuscrito",
                "Elige DOCX, TXT, RTF o el .scrivx de Scrivener 2 o 3. Se importan texto y formato básico en una historia nueva. Los adjuntos quedan en el original.",
                "Importar",
            ),
            Self::Compile => (
                "Exportar manuscrito",
                "Se incluirán los documentos marcados del manuscrito, en orden. Las notas y la investigación quedan fuera.",
                "Exportar",
            ),
        }
    }
}
pub(crate) struct Request {
    pub(crate) path: PathBuf,
    pub(crate) operation: Operation,
    source: Option<PathBuf>,
    edition: Edition,
    story: Option<(String, lunita_domain::Template)>,
}
impl Request {
    pub(crate) fn story(path: PathBuf, title: String, template: lunita_domain::Template) -> Self {
        Self {
            path,
            operation: Operation::New,
            source: None,
            edition: Edition::new(Output::Plain),
            story: Some((title, template)),
        }
    }
    pub(super) fn open(path: PathBuf) -> Self {
        Self {
            operation: Operation::Open,
            path,
            source: None,
            edition: Edition::new(Output::Plain),
            story: None,
        }
    }
    pub(crate) fn open_session(self, lib: lunita_application::SharedLibrary) -> Result<Opened> {
        let file = match self.operation {
            Operation::Open => lib.open(&self.path)?,
            Operation::New => {
                let (title, template) = self.story.ok_or(Failure::Foreign)?;
                lib.create_from(&self.path, &title, template)?
            }
            Operation::Import => {
                lib.import(self.source.as_deref().ok_or(Failure::Foreign)?, &self.path)?
            }
            Operation::Copy | Operation::Compile => return Err(Failure::Foreign),
        };
        Ok(file)
    }
}

#[derive(Default)]
pub(super) struct Files {
    pub(super) active: bool,
    queued: Option<Request>,
    pub(super) ready: Option<Box<Opened>>,
    edition: Option<Edition>,
}
fn extension(format: Output) -> &'static str {
    match format {
        Output::Markdown => "md",
        Output::Html => "html",
        Output::Plain => "txt",
        Output::Docx => "docx",
        Output::Epub => "epub",
        Output::Pdf => "pdf",
    }
}
pub(super) fn resolve(dir: &Path, value: &str) -> Result<PathBuf> {
    let value = value.trim();
    if value.is_empty() || value.ends_with('/') || Path::new(value).file_name().is_none() {
        return Err(Failure::Message(
            "Indica el nombre y la ubicación del archivo.".into(),
        ));
    }
    Ok(dir.join(value))
}
pub(super) fn add_extension(mut path: PathBuf, ext: &str) -> PathBuf {
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
    {
        path.as_mut_os_string().push(format!(".{ext}"));
    }
    path
}

pub(super) fn path_field(
    name: &'static str,
    state: &Entity<InputState>,
    read: bool,
    dir: &Path,
    error: &Entity<Option<String>>,
    compact: bool,
) -> AnyElement {
    let field = state.clone();
    let dir = dir.to_path_buf();
    let error = error.clone();
    let browse = tool(("browse", state.entity_id().as_u64()),"folder-open","Examinar archivos")
        .when(!compact, |b| b.outline().label("Elegir…"))
        .when(compact, |b| b.small())
        .on_click(move |_, w, cx| {
            let field = field.clone();
            let error = error.clone();
            let target = dir.join(field.read(cx).value().as_ref());
            let outcome = if read {
                let result = cx.prompt_for_paths(file_options());
                cx.spawn(async move |_| {
                    result.await.map(|r|r.map(|paths|paths.and_then(|list|list.into_iter().next())))
                })
            } else {
                let result = cx.prompt_for_new_path(
                    target.parent().unwrap_or(&dir),
                    target.file_name().and_then(|s|s.to_str()),
                );
                cx.spawn(async move |_| result.await)
            };
            w.spawn(cx, async move |cx| {
                let path = outcome.await;
                _ = cx.update(|w, cx| {
                    match path {
                        Ok(Ok(Some(path))) => field.update(cx,|f,cx|{
                            f.set_value(path.display().to_string(),w,cx);
                            f.focus(w,cx);
                        }),
                        Ok(Ok(None)) => return,
                        _ => error.update(cx,|msg,_|*msg=Some(
                            "El selector del sistema no está disponible. Puedes escribir o pegar la ruta.".into()
                        )),
                    }
                    w.refresh();
                });
            }).detach();
        });
    let label = div().text_sm().font_weight(FontWeight::MEDIUM).child(name);
    let input = h_flex()
        .gap_2()
        .child(
            div().flex_1().min_w_0().child(
                Input::new(state)
                    .aria_label(name)
                    .when(compact, |v| v.small()),
            ),
        )
        .child(browse);
    if compact {
        h_flex()
            .gap_2()
            .flex_none()
            .child(label.w(rems(5.)).flex_none())
            .child(input.flex_1().min_w_0())
            .into_any_element()
    } else {
        v_flex()
            .gap_1p5()
            .child(label)
            .child(input)
            .into_any_element()
    }
}

fn file_options() -> PathPromptOptions {
    PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some("Abrir".into()),
    }
}

/// Let a working desktop portal handle Ctrl+O directly. The path form
/// remains available in minimal sessions without a file chooser.
pub(crate) fn dialog(
    operation: Operation,
    dir: PathBuf,
    title: String,
    w: &mut Window,
    cx: &mut App,
    submit: impl Fn(Request, &mut Window, &mut App) -> Result<()> + 'static,
) {
    match operation {
        Operation::New => crate::new_story::NewStory::modal(dir, w, cx, submit),
        Operation::Open => {
            let choose = cx.prompt_for_paths(file_options());
            w.spawn(cx, async move |cx| {
                let selected = choose.await;
                _ = cx.update(move |w, cx| match selected {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next()
                            && let Err(error) = submit(Request::open(path), w, cx)
                        {
                            w.push_notification(
                                gpui_kit::component::notification::Notification::error(
                                    error.to_string(),
                                ),
                                cx,
                            );
                        }
                    }
                    Ok(Ok(None)) => (),
                    _ => path_dialog(operation, dir, title, w, cx, submit),
                });
            })
            .detach();
        }
        _ => path_dialog(operation, dir, title, w, cx, submit),
    }
}

fn path_dialog(
    operation: Operation,
    dir: PathBuf,
    title: String,
    w: &mut Window,
    cx: &mut App,
    submit: impl Fn(Request, &mut Window, &mut App) -> Result<()> + 'static,
) {
    let (heading, helper, ok) = operation.labels();
    let initial = match operation {
        Operation::New => unreachable!("creation owns its form"),
        Operation::Open => String::new(),
        Operation::Import => "Importado.lun".into(),
        Operation::Copy => format!("{title} - copia.lun"),
        Operation::Compile => unreachable!("publishing owns its form"),
    };
    let clean = initial.replace(['/', '\n', '\r'], "-");
    let target = cx.new(|cx| {
        InputState::new(w, cx)
            .placeholder("Nombre del archivo o ubicación")
            .default_value(clean)
    });
    let source = (operation == Operation::Import)
        .then(|| cx.new(|cx| InputState::new(w, cx).placeholder("DOCX, TXT, RTF o .scrivx")));
    let focus = source.clone().unwrap_or_else(|| target.clone());
    let error = cx.new(|_| None::<String>);
    let submit = Rc::new(submit);
    w.open_dialog(cx, move |d, w, cx| {
        let state = target.clone();
        let original = source.clone();
        let folder = dir.clone();
        let issue = error.clone();
        let send = Rc::clone(&submit);
        let compact = w.viewport_size().height / w.rem_size() < 25.;
        let helper = if compact && operation == Operation::Import {
            "Se creará una copia sin adjuntos."
        } else {
            helper
        };
        let hint = || {
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(helper)
        };
        d.title(heading)
            .centered()
            .w((w.rem_size() * 35.).min(w.viewport_size().width * 0.94))
            .child(
                v_flex()
                    .gap(rems(if compact { 0.48 } else { 0.75 }))
                    .when(!compact, |col| col.child(hint()))
                    .when_some(source.as_ref(), |col, s| {
                        col.child(path_field("Original", s, true, &dir, &error, compact))
                    })
                    .child(path_field(
                        if operation == Operation::Open {
                            "Proyecto"
                        } else {
                            "Guardar en"
                        },
                        &target,
                        operation == Operation::Open,
                        &dir,
                        &error,
                        compact,
                    ))
                    .when_some(error.read(cx).clone(), |d, msg| {
                        d.child(div().text_sm().text_color(cx.theme().danger).child(msg))
                    })
                    .child(
                        div()
                            .text_size(tiny())
                            .text_color(cx.theme().muted_foreground)
                            .truncate()
                            .child(if compact {
                                format!("En {}", dir.display())
                            } else {
                                format!("Carpeta predeterminada · {}", dir.display())
                            }),
                    )
                    .when(compact, |d| d.child(hint())),
            )
            .footer(
                DialogFooter::new()
                    .child(DialogClose::new().trigger(|b| b.outline().label("Cancelar")))
                    .child(DialogAction::new().child(Button::new("submit").primary().label(ok))),
            )
            .on_ok(move |_, w, cx| {
                let mut run = || -> Result<()> {
                    let mut path = resolve(&folder, &state.read(cx).value())?;
                    if operation != Operation::Open {
                        path = add_extension(path, "lun");
                    }
                    let source = original
                        .as_ref()
                        .map(|s| resolve(&folder, &s.read(cx).value()))
                        .transpose()?;
                    send(
                        Request {
                            operation,
                            path,
                            source,
                            edition: Edition::new(Output::Plain),
                            story: None,
                        },
                        w,
                        cx,
                    )
                };
                match run() {
                    Ok(()) => true,
                    Err(err) => {
                        issue.update(cx, |error, _| *error = Some(err.to_string()));
                        w.refresh();
                        false
                    }
                }
            })
    });
    w.on_next_frame(move |w, cx| {
        focus.update(cx, |f, cx| {
            f.focus(w, cx);
            f.select_all(w, cx);
        })
    });
}

impl Studio {
    pub(super) fn file_dialog(&self, operation: Operation, w: &mut Window, cx: &mut Context<Self>) {
        let owner = cx.weak_entity();
        let dir = self.library.default_dir();
        let title = self.book.read(cx).project().title().to_owned();
        if operation == Operation::Compile {
            let preview = publication::Preview::new(self.book.read(cx).project());
            publication::show(owner, preview, self.files.edition.clone(), dir, w, cx);
            return;
        }
        dialog(operation, dir, title, w, cx, move |req, w, cx| {
            owner
                .update(cx, |s, cx| s.submit(req, w, cx))
                .map_err(|_| Failure::Disconnected)?
        });
    }
    pub(super) fn submit(
        &mut self,
        request: Request,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        if self.files.active || self.closing {
            return Err(Failure::Message("Ya hay una operación en curso.".into()));
        }
        if request.operation == Operation::Open && request.path == self.path {
            return Ok(());
        }
        self.notice = None;
        if request.operation == Operation::Compile {
            self.files.edition = Some(request.edition.clone());
        }
        self.files.active = true;
        self.files.queued = Some(request);
        self.advance_files(false, w, cx);
        Ok(())
    }

    // If a save is in flight, wait for it before taking a copy. This prevents
    // snapshot rows appearing twice. A copy remains available after disk errors.
    pub(super) fn advance_files(&mut self, failed: bool, w: &mut Window, cx: &mut Context<Self>) {
        let b = self.book.read(cx);
        let copy = self
            .files
            .queued
            .as_ref()
            .is_some_and(|q| q.operation == Operation::Copy);
        if failed && !copy {
            self.files = Files::default();
            return;
        }
        if matches!(b.state(), SaveState::Saving) {
            return;
        }
        if b.is_dirty() && !copy {
            self.save(w, cx);
            return;
        }
        if self.files.ready.is_some() && self.checkpoint(true, w, cx) {
            return;
        }
        if let Some(ready) = self.files.ready.take() {
            self.remember_place(cx);
            *self = Self::new(
                Arc::clone(&self.library),
                Arc::clone(&self.editor.read(cx).speller),
                *ready,
                self.writer.clone(),
                self.prefs.clone(),
                w,
                cx,
            );
            cx.notify();
            return;
        }
        let Some(req) = self.files.queued.take() else {
            return;
        };
        let library = Arc::clone(&self.library);
        let book = self.book.clone();
        let io = self.io.clone();
        let pending = copy.then(|| self.book.read(cx).pending());
        let op = req.operation;
        let path = req.path.clone();
        cx.spawn_in(w, async move |this, cx| {
            let result = match op {
                Operation::Copy => io
                    .run(move |repo| repo.copy(&req.path, &pending.unwrap()))
                    .await
                    .map(|()| None),
                Operation::Compile => io
                    .run(move |repo| repo.publish(&req.path, &req.edition))
                    .await
                    .map(|()| None),
                _ => {
                    cx.background_spawn(async move {
                        req.open_session(library).map(|s| Some(Box::new(s)))
                    })
                    .await
                }
            };
            _ = this.update_in(cx, |s, w, cx| {
                if s.book != book {
                    return;
                }
                match result {
                    Ok(Some(ready)) => {
                        s.files.ready = Some(ready);
                        s.advance_files(false, w, cx);
                    }
                    Ok(None) => {
                        s.files.active = false;
                        let action = if copy {
                            "Copia guardada"
                        } else {
                            "Manuscrito exportado"
                        };
                        let name = path
                            .file_name()
                            .unwrap_or(path.as_os_str())
                            .to_string_lossy()
                            .into_owned();
                        w.push_notification(
                            gpui_kit::component::notification::Notification::success(name)
                                .title(action)
                                .content(move |_, _, cx| {
                                    let path = path.clone();
                                    h_flex()
                                        .mt_1()
                                        .child(
                                            Button::new("reveal-file")
                                                .ghost()
                                                .small()
                                                .px_0()
                                                .text_color(cx.theme().primary)
                                                .icon(icon("folder-open"))
                                                .label("Ver en la carpeta")
                                                .tooltip(path.display().to_string())
                                                .on_click(cx.listener(move |notice, _, w, cx| {
                                                    cx.reveal_path(&path);
                                                    notice.dismiss(w, cx);
                                                })),
                                        )
                                        .into_any_element()
                                }),
                            cx,
                        );
                    }
                    Err(err) => {
                        s.files.active = false;
                        s.notice = Some(if copy {
                            format!("No se guardó la copia. {err}")
                        } else {
                            err.to_string()
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn project_menu(
        &self,
        space: f32,
        title_width: f32,
        cx: &Context<Self>,
    ) -> AnyElement {
        let owner = cx.weak_entity();
        let title = self.book.read(cx).project().title().to_owned();
        let recent = self
            .prefs
            .recent
            .iter()
            .filter(|p| **p != self.path)
            .cloned()
            .collect::<Vec<_>>();
        let show_title = space > 33. && title_width >= 1.;
        Button::new("project-menu")
            .ghost()
            .px_0p5()
            .tooltip(title.clone())
            .accessibility_label("Menú del proyecto")
            .child(
                h_flex()
                    .gap_1p5()
                    .text_size(rems(0.96))
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(show_title, |v| {
                        v.child(div().max_w(rems(title_width)).truncate().child(title))
                    })
                    .child(icon(if show_title { "chevron-down" } else { "menu" }).size_3p5()),
            )
            .dropdown_menu(move |mut m: PopupMenu, w, cx| {
                let field = |name, symbol, action| {
                    let owner = owner.clone();
                    PopupMenuItem::new(name)
                        .icon(icon(symbol))
                        .on_click(move |_, w, cx| {
                            _ = owner.update(cx, |s, cx| s.prompt(action, w, cx));
                        })
                };
                let op = |name, symbol, operation| {
                    let owner = owner.clone();
                    PopupMenuItem::new(name)
                        .icon(icon(symbol))
                        .on_click(move |_, w, cx| {
                            _ = owner.update(cx, |s, cx| s.file_dialog(operation, w, cx));
                        })
                };
                // A second menu over the first would intercept wheel events
                // before users could reach Save or Quit on a narrow window.
                let inline_recent = !recent.is_empty() && space <= 46.;
                let home_label = if inline_recent {
                    "Inicio y recientes"
                } else {
                    "Volver a Inicio"
                };
                let home = owner.clone();
                m = fit_menu(m, w)
                    .item(PopupMenuItem::new(home_label).icon(icon("house")).on_click(
                        move |_, w, cx| {
                            _ = home.update(cx, |s, cx| s.home(w, cx));
                        },
                    ))
                    .separator()
                    .item(op("Nueva historia…", "book-plus", Operation::New))
                    .item(op("Abrir historia…", "folder-open", Operation::Open));
                if !recent.is_empty() && !inline_recent {
                    let owner = owner.clone();
                    let recent = recent.clone();
                    m = m.submenu("Recientes", w, cx, move |mut menu, w, _| {
                        for path in &recent {
                            let owner = owner.clone();
                            let path = path.clone();
                            let label = path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned();
                            menu =
                                menu.item(PopupMenuItem::new(label).on_click(move |_, w, cx| {
                                    _ = owner.update(cx, |s, cx| {
                                        if let Err(e) = s.submit(Request::open(path.clone()), w, cx)
                                        {
                                            s.notice = Some(e.to_string());
                                            cx.notify();
                                        }
                                    });
                                }));
                        }
                        fit_menu(menu, w).max_w(w.rem_size() * 24.)
                    });
                }
                m.separator()
                    .item(field("Nombre del proyecto", "pencil", Field::ProjectName))
                    .item(field("Meta del manuscrito", "target", Field::BookGoal))
                    .item(
                        PopupMenuItem::new("Progreso de escritura…")
                            .icon(icon("chart-no-axes-column"))
                            .action(Box::new(super::Progress)),
                    )
                    .separator()
                    .item(op("Importar manuscrito…", "file-input", Operation::Import))
                    .item(op("Guardar una copia…", "copy", Operation::Copy))
                    .item(
                        PopupMenuItem::new("Copias de seguridad…")
                            .icon(icon("database-backup"))
                            .action(Box::new(super::ShowBackups)),
                    )
                    .item(op("Exportar manuscrito…", "book-up", Operation::Compile))
                    .separator()
                    .item(
                        PopupMenuItem::new("Salir de Lunita")
                            .icon(icon("x"))
                            .action(Box::new(super::Quit)),
                    )
            })
            .into_any_element()
    }

    pub(super) fn banner(&self, w: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        let error = match self.book.read(cx).state() {
            SaveState::Error(message) => Some(message.to_owned()),
            _ => None,
        };
        if error.is_none() && self.notice.is_none() {
            return None;
        }

        // A failed rescue must stay visible alongside the original save error.
        // Dismissing the secondary notice never dismisses the pending changes.
        let compact = content_size(w).width < w.rem_size() * 46.;
        let color = cx.theme().danger;
        let line = |id: &'static str, message: String| {
            div()
                .id(id)
                .role(Role::Alert)
                .aria_label(message.clone())
                .test_support()
                .flex_1()
                .min_w_0()
                .text_sm()
                .text_color(color)
                .line_clamp(3)
                .child(message)
        };
        let panel = v_flex()
            .w_full()
            .flex_none()
            .px_3()
            .py_1p5()
            .gap_1()
            .bg(color.opacity(0.08));
        let panel = if let Some(message) = error {
            let warning = h_flex()
                .gap_2()
                .min_w_0()
                .when(!compact, |v| v.flex_1())
                .when(compact, |v| v.w_full())
                .child(icon("circle-alert").flex_none().text_color(color))
                .child(line(
                    "save-error",
                    format!("Cambios sin guardar. {message}"),
                ));
            let actions = h_flex()
                .gap_2()
                .flex_none()
                .child(
                    Button::new("save")
                        .primary()
                        .when(compact, |b| b.small())
                        .label("Reintentar")
                        .disabled(self.files.active)
                        .on_click(cx.listener(|s, _, w, cx| s.save(w, cx))),
                )
                .child(
                    Button::new("rescue")
                        .outline()
                        .when(compact, |b| b.small())
                        .label("Guardar copia")
                        .disabled(self.files.active)
                        .on_click(cx.listener(|s, _, w, cx| s.file_dialog(Operation::Copy, w, cx))),
                );
            panel.child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .when(compact, |row| row.flex_col().items_start())
                    .child(warning)
                    .child(actions),
            )
        } else {
            panel
        };
        Some(
            panel
                .when_some(self.notice.clone(), |v, notice| {
                    v.child(
                        h_flex()
                            .w_full()
                            .gap_2()
                            .child(line("file-notice", notice))
                            .child(tool("dismiss", "x", "Cerrar aviso").on_click(cx.listener(
                                |s, _, _, cx| {
                                    s.notice = None;
                                    cx.notify();
                                },
                            ))),
                    )
                })
                .into_any_element(),
        )
    }
}

pub(super) fn import_report(
    report: lunita_application::ImportReport,
    w: &mut Window,
    cx: &mut App,
) {
    use gpui_kit::component::notification::Notification;
    if report.origin == lunita_application::ImportOrigin::Docx {
        let message = format!(
            "Secciones con texto · {}\nObjetos y referencias en el original · {}\nComprueba el orden y el formato antes de compartir.",
            number(report.nonempty),
            number(report.external_resources)
        );
        let notice = if report.external_resources > 0 {
            Notification::warning(message).autohide(false)
        } else {
            Notification::success(message)
        };
        w.push_notification(notice.title("Importación de Word"), cx);
        return;
    }
    let mut message = format!(
        "Documentos con texto · {}\nDocumentos vacíos · {}\nRecursos en el original · {}",
        number(report.nonempty),
        number(report.empty),
        number(report.external_resources)
    );
    let notification = if report.empty > 0 {
        message.push_str("\nSi falta texto, comprueba que la carpeta Files esté completa.");
        Notification::warning(message).autohide(false)
    } else {
        Notification::success(message)
    };
    w.push_notification(notification.title("Importación de Scrivener"), cx);
}

impl Studio {
    pub(super) fn choose_picture(
        &mut self,
        editor: &Entity<crate::editor::Editor>,
        path: Option<PathBuf>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(target) = editor.read(cx).spelling_target(cx) else {
            return;
        };
        if self.importing_picture {
            return;
        }
        self.importing_picture = true;
        cx.notify();
        let position = editor.read(cx).position();
        let editor = editor.clone();
        let library = Arc::clone(&self.library);
        let picker = path.is_none().then(|| cx.prompt_for_paths(file_options()));
        cx.spawn_in(w, async move |this, cx| {
            let path = match picker {
                Some(picker) => match picker.await {
                    Ok(Ok(paths)) => Ok(paths.and_then(|mut p| p.pop())),
                    _ => Err(Failure::Message(
                        "El selector no está disponible. Arrastra un PNG o JPEG al texto.".into(),
                    )),
                },
                None => Ok(path),
            };
            let result = match path {
                Ok(Some(path)) => {
                    cx.background_spawn(async move { library.load_picture(&path).map(Some) })
                        .await
                }
                Ok(None) => Ok(None),
                Err(error) => Err(error),
            };
            _ = this.update_in(cx, |s, w, cx| {
                s.importing_picture = false;
                match result {
                    Ok(None) => (),
                    Ok(Some(image))
                        if s.plan.mode == super::Mode::Write
                            && !s.closing
                            && s.editor == editor
                            && editor.read(cx).id == target.id
                            && target.matches_text(s.book.read(cx))
                            && editor.read(cx).position() == position
                            && editor.read(cx).spelling_target(cx).is_some() =>
                    {
                        editor.update(cx, |e, cx| e.insert_picture(image, w, cx));
                    }
                    Ok(Some(_)) => {
                        s.notice =
                            Some("Cambió el punto de inserción. Vuelve a elegir la imagen.".into())
                    }
                    Err(e) => s.notice = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_names_keep_dots_and_prevent_wrong_project_suffixes() {
        assert_eq!(
            add_extension(PathBuf::from("Parte 2.1"), "lun"),
            PathBuf::from("Parte 2.1.lun")
        );
        assert_eq!(
            add_extension(PathBuf::from("Libro.LUN"), "lun"),
            PathBuf::from("Libro.LUN")
        );
        assert!(resolve(Path::new("/tmp"), "   ").is_err());
        assert_eq!(
            resolve(Path::new("/tmp"), "Vera.lun").unwrap(),
            Path::new("/tmp/Vera.lun")
        );
    }
}
