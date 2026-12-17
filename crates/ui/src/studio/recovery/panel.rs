use super::{super::files, Origin};
use crate::{dates, theme, widgets::*};
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, Role, Subscription, TestSupportExt as _, Window,
    component::{
        ActiveTheme, Disableable, Sizable, WindowExt,
        button::{Button, ButtonVariants},
        checkbox::Checkbox,
        h_flex,
        input::{Input, InputEvent, InputState},
        v_flex,
    },
    div,
    prelude::*,
    rems, uniform_list,
};
use lunita_application::{AUTOMATIC_LIMIT, Backup, BackupKind, Catalog, Failure, SharedLibrary};
use std::sync::Arc;

enum Screen {
    List,
    Restore(Backup),
    Delete(Backup),
}

pub(super) struct Center {
    origin: Origin,
    library: SharedLibrary,
    catalog: Catalog,
    screen: Screen,
    enabled: bool,
    busy: bool,
    error: Entity<Option<String>>,
    target: Entity<InputState>,
    filter: Entity<InputState>,
    _search: Subscription,
}

impl Center {
    pub(super) fn open(
        origin: Origin,
        library: SharedLibrary,
        enabled: bool,
        w: &mut Window,
        cx: &mut App,
    ) {
        let form = cx.new(|cx: &mut Context<Self>| {
            let filter = cx.new(|cx| InputState::new(w, cx).placeholder("Buscar una historia…"));
            let search = cx.subscribe(&filter, |_, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            });
            let mut s = Self {
                origin,
                library,
                catalog: Catalog::default(),
                screen: Screen::List,
                enabled,
                busy: true,
                error: cx.new(|_| None),
                target: cx.new(|cx| InputState::new(w, cx).placeholder("Archivo de destino")),
                filter,
                _search: search,
            };
            s.refresh(cx);
            s
        });
        w.open_dialog(cx, move |d, w, _| {
            let form = form.clone();
            d.title("Copias de seguridad")
                .centered()
                .w((w.rem_size() * 42.).min(w.viewport_size().width * 0.94))
                .child(form.clone())
                .on_ok(move |_, w, cx| {
                    form.update(cx, |s, cx| s.restore(w, cx));
                    false
                })
        });
    }

    pub(super) fn problem(&mut self, message: String, cx: &mut Context<Self>) {
        self.busy = false;
        self.error.update(cx, |v, _| *v = Some(message));
        cx.notify();
    }

    fn set(&mut self, screen: Screen, cx: &mut Context<Self>) {
        self.error.update(cx, |v, _| *v = None);
        self.screen = screen;
        cx.notify();
    }

    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        self.busy = true;
        self.set(Screen::List, cx);
        let source = match &self.origin {
            Origin::Welcome(_) => None,
            Origin::Project(_, path) => Some(path.clone()),
        };
        let lib = Arc::clone(&self.library);
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { lib.backups(source.as_deref()) })
                .await;
            _ = this.update(cx, |s, cx| match result {
                Ok(list) => {
                    s.catalog = list;
                    s.busy = false;
                    cx.notify();
                }
                Err(e) => s.problem(e.to_string(), cx),
            });
        })
        .detach();
    }

    fn create(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Origin::Project(owner, _) = &self.origin else {
            return;
        };
        if self.busy {
            return;
        }
        self.busy = true;
        let panel = cx.weak_entity();
        let result = owner
            .update(cx, |s, cx| s.manual_backup(panel, w, cx))
            .unwrap_or(Err(Failure::Disconnected));
        if let Err(e) = result {
            self.problem(e.to_string(), cx);
        }
        cx.notify();
    }

    fn confirm_restore(&mut self, item: Backup, w: &mut Window, cx: &mut Context<Self>) {
        let title = item.title.replace(['/', '\\', '\n', '\r', '\0'], "-");
        let name = format!(
            "{} - recuperada.lun",
            title.chars().take(56).collect::<String>()
        );
        self.target.update(cx, |f, cx| f.set_value(name, w, cx));
        self.set(Screen::Restore(item), cx);
    }

    fn restore(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Screen::Restore(item) = &self.screen else {
            return;
        };
        if self.busy {
            return;
        }
        let dir = self.library.default_dir();
        let path = match files::resolve(&dir, &self.target.read(cx).value()) {
            Ok(p) => files::add_extension(p, "lun"),
            Err(e) => {
                self.problem(e.to_string(), cx);
                return;
            }
        };
        let key = item.key.clone();
        let library = Arc::clone(&self.library);
        self.busy = true;
        cx.notify();
        cx.spawn_in(w, async move |this, cx| {
            let result = cx
                .background_spawn(async move { library.recover(&key, &path).map(|_| path) })
                .await;
            _ = this.update_in(cx, |s, w, cx| match result {
                Err(e) => s.problem(e.to_string(), cx),
                Ok(path) => match s.origin.open_project(path.clone(), w, cx) {
                    Ok(()) => w.close_dialog(cx),
                    Err(e) => s.problem(
                        format!("Se recuperó el proyecto en {}. {e}", path.display()),
                        cx,
                    ),
                },
            });
        })
        .detach();
    }

    fn remove(&mut self, cx: &mut Context<Self>) {
        let Screen::Delete(item) = &self.screen else {
            return;
        };
        if self.busy {
            return;
        }
        let key = item.key.clone();
        let lib = Arc::clone(&self.library);
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { lib.delete_backup(&key) })
                .await;
            _ = this.update(cx, |s, cx| match result {
                Ok(()) => s.refresh(cx),
                Err(e) => s.problem(e.to_string(), cx),
            });
        })
        .detach();
    }
}

fn file_size(bytes: u64) -> String {
    if bytes < 1_048_576 {
        format!("{} KiB", number(bytes.div_ceil(1024) as usize))
    } else {
        format!("{:.1} MiB", bytes as f64 / 1_048_576.).replace('.', ",")
    }
}

fn description(item: &Backup, now: &jiff::Zoned) -> String {
    let kind = if item.kind == BackupKind::Manual {
        "Manual"
    } else {
        "Automática"
    };
    format!(
        "{} · {kind} · {} · {}",
        dates::snapshot(item.created, now),
        word_label(item.words),
        file_size(item.bytes)
    )
}

impl Center {
    fn row(
        &self,
        index: usize,
        now: &jiff::Zoned,
        small: bool,
        cx: &App,
        owner: gpui_kit::WeakEntity<Self>,
    ) -> AnyElement {
        let item = &self.catalog.entries[index];
        let recover = item.clone();
        let delete = item.clone();
        let t = cx.theme();
        let source = item.source.display().to_string();
        let caption = description(item, now);
        let recipient = owner.clone();
        let restore = Button::new(("recover", index))
            .small()
            .outline()
            .accessibility_label(format!("Recuperar {}", item.title))
            .tooltip("Recuperar en un proyecto nuevo")
            .when(!small, |b| b.label("Recuperar…"))
            .when(small, |b| b.icon(icon("archive-restore")))
            .disabled(self.busy)
            .on_click(move |_, w, cx| {
                _ = recipient.update(cx, |s, cx| s.confirm_restore(recover.clone(), w, cx));
            });
        let remove = tool(("remove-backup", index), "trash", "Eliminar esta copia…")
            .small()
            .disabled(self.busy)
            .on_click(move |_, _, cx| {
                _ = owner.update(cx, |s, cx| s.set(Screen::Delete(delete.clone()), cx));
            });
        h_flex()
            .gap_2()
            .pr_2()
            .pl_3()
            .w_full()
            .h(rems(if small { 6.1 } else { 5.2 }))
            .border_b_1()
            .border_color(t.border)
            .child(
                v_flex()
                    .min_w_0()
                    .flex_1()
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(item.title.clone()),
                    )
                    .child(
                        div()
                            .id(("backup-info", index))
                            .test_support()
                            .role(Role::Label)
                            .aria_label(caption.clone())
                            .text_size(tiny())
                            .text_color(t.muted_foreground)
                            .line_clamp(2)
                            .child(caption),
                    )
                    .child(
                        div()
                            .text_size(tiny())
                            .text_color(t.muted_foreground)
                            .truncate()
                            .child(source),
                    ),
            )
            .child(restore)
            .child(remove)
            .into_any_element()
    }

    fn list(&self, small: bool, w: &Window, cx: &Context<Self>) -> AnyElement {
        let source = matches!(self.origin, Origin::Project(..));
        let needle = self.filter.read(cx).value().trim().to_lowercase();
        let found = self
            .catalog
            .entries
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                needle.is_empty()
                    || item.title.to_lowercase().contains(&needle)
                    || item
                        .source
                        .to_string_lossy()
                        .to_lowercase()
                        .contains(&needle)
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        let t = cx.theme();
        let now = jiff::Zoned::now();
        let available = w.viewport_size().height / w.rem_size();
        let status = if self.enabled {
            format!(
                "Al cerrar y cada 15 minutos si hay cambios. Se conservan las últimas {AUTOMATIC_LIMIT} por historia."
            )
        } else {
            "La protección automática está desactivada en este equipo. Tus copias existentes se conservan.".into()
        };
        let automatic = Checkbox::new("automatic-backups")
            .label("Copias automáticas")
            .checked(self.enabled)
            .disabled(self.busy)
            .on_change(cx.listener(|s, value: &bool, w, cx| {
                s.enabled = *value;
                s.origin.set_enabled(*value, w, cx);
                cx.notify();
            }));
        let create = Button::new("create-backup")
            .primary()
            .icon(icon("database-backup"))
            .label("Crear copia")
            .disabled(self.busy)
            .on_click(cx.listener(|s, _, w, cx| s.create(w, cx)));
        let top = h_flex()
            .w_full()
            .gap_3()
            .p_3()
            .rounded_lg()
            .flex_none()
            .when(small, |v| v.flex_col().items_start().gap_2())
            .when(!small, |v| {
                v.child(icon("shield-check").size_6().text_color(t.primary))
            })
            .bg(t.sidebar)
            .border_1()
            .border_color(t.border)
            .child(
                v_flex()
                    .min_w_0()
                    .gap_1()
                    .when(!small, |v| v.flex_1())
                    .child(automatic)
                    .child(
                        div()
                            .text_size(tiny())
                            .text_color(t.muted_foreground)
                            .child(status),
                    ),
            )
            .when(source, |v| v.child(create));
        let empty = found.is_empty();
        let rows = if empty {
            let text = if self.busy {
                "Preparando copias…"
            } else if !needle.is_empty() {
                "No se encontraron historias."
            } else {
                "Aún no hay copias de seguridad."
            };
            v_flex()
                .w_full()
                .items_center()
                .justify_center()
                .gap_2()
                .py_5()
                .child(
                    icon("archive-restore")
                        .size_6()
                        .text_color(t.muted_foreground),
                )
                .child(
                    div()
                        .id("backups-empty")
                        .test_support()
                        .role(Role::Label)
                        .aria_label(text)
                        .text_sm()
                        .child(text),
                )
                .into_any_element()
        } else {
            let owner = cx.entity();
            let height = (available - 19.)
                .clamp(6.5, 20.8)
                .min(found.len() as f32 * if small { 6.1 } else { 5.2 } + 0.25);
            div()
                .w_full()
                .flex_none()
                .overflow_hidden()
                .rounded_lg()
                .border_1()
                .border_color(t.border)
                .h(rems(height))
                .child(
                    uniform_list("backup-list", found.len(), move |range, _, cx| {
                        let mut rows = Vec::with_capacity(range.len());
                        owner.read_with(cx, |s, cx| {
                            for i in range {
                                if let Some(index) = found.get(i)
                                    && *index < s.catalog.entries.len()
                                {
                                    rows.push(s.row(*index, &now, small, cx, owner.downgrade()));
                                }
                            }
                        });
                        rows
                    })
                    .size_full(),
                )
                .into_any_element()
        };
        let location = self.library.backup_dir().display().to_string();
        v_flex()
            .w_full()
            .flex_none()
            .gap_3()
            .child(top)
            .when(
                !source && (!self.catalog.entries.is_empty() || !needle.is_empty()),
                |v| v.child(Input::new(&self.filter).aria_label("Buscar entre las copias")),
            )
            .child(rows)
            .when(self.catalog.unreadable != 0, |v| {
                v.child(div().text_sm().text_color(t.danger).child(format!(
                    "Copias que no se pudieron leer · {}",
                    number(self.catalog.unreadable)
                )))
            })
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(tiny())
                            .text_color(t.muted_foreground)
                            .child(format!("En este equipo · {location}")),
                    )
                    .child(
                        tool("copy-location", "copy", "Copiar ruta de las copias")
                            .small()
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                    location.clone(),
                                ));
                            }),
                    ),
            )
            .into_any_element()
    }
}
impl Render for Center {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let small = w.viewport_size().width / w.rem_size() < 36.;
        let t = cx.theme();
        let body = match &self.screen {
            Screen::List => self.list(small, w, cx),
            Screen::Restore(item) | Screen::Delete(item) => {
                let restore = matches!(self.screen, Screen::Restore(_));
                let hint = if restore {
                    "La copia se abrirá como otra historia. El archivo original se conservará."
                } else {
                    "Esta copia se eliminará de forma permanente. El proyecto original y las demás copias se conservarán."
                };
                let dir = self.library.default_dir();
                let cancel = Button::new("backup-back")
                    .outline()
                    .label("Cancelar")
                    .disabled(self.busy)
                    .on_click(cx.listener(|s, _, _, cx| s.set(Screen::List, cx)));
                let action = if restore {
                    Button::new("restore-confirm")
                        .primary()
                        .label("Recuperar y abrir")
                        .on_click(cx.listener(|s, _, w, cx| s.restore(w, cx)))
                } else {
                    Button::new("delete-confirm")
                        .danger()
                        .label("Eliminar copia")
                        .on_click(cx.listener(|s, _, _, cx| s.remove(cx)))
                };
                v_flex()
                    .w_full()
                    .flex_none()
                    .gap_3()
                    .child(
                        div()
                            .font_family(theme::PROSE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_xl()
                            .truncate()
                            .child(item.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(tiny())
                            .text_color(t.muted_foreground)
                            .child(description(item, &jiff::Zoned::now())),
                    )
                    .child(div().text_sm().child(hint))
                    .when(restore, |v| {
                        v.child(files::path_field(
                            "Guardar en",
                            &self.target,
                            false,
                            &dir,
                            &self.error,
                            false,
                        ))
                        .child(
                            div()
                                .text_size(tiny())
                                .text_color(t.muted_foreground)
                                .truncate()
                                .child(format!("Carpeta · {}", dir.display())),
                        )
                    })
                    .child(
                        h_flex()
                            .w_full()
                            .gap_2()
                            .justify_end()
                            .flex_wrap()
                            .child(cancel)
                            .child(action.disabled(self.busy)),
                    )
                    .into_any_element()
            }
        };
        v_flex()
            .w_full()
            .flex_none()
            .gap_2()
            .child(body)
            .when_some(self.error.read(cx).clone(), |v, message| {
                v.child(div().text_sm().text_color(t.danger).child(message))
            })
    }
}
