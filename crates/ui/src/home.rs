//! Welcome and resume. Showing this screen does not open a single project.
use crate::{Desktop, Launch, studio::files::Operation, theme, widgets::*};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, ExternalPaths, FontWeight, KeyBinding,
    ObjectFit, Role, TestSupportExt as _, Window, actions,
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
        h_flex,
        scroll::ScrollableElement as _,
        v_flex,
    },
    div, ease_out_quint, img,
    prelude::*,
    rems,
};
use std::time::Duration;

actions!(
    welcome,
    [Create, Open, Import, Theme, Example, Quit, CancelStory]
);
pub(super) fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", CancelStory, Some("Welcome")),
        KeyBinding::new("ctrl-n", Create, Some("Welcome")),
        KeyBinding::new("ctrl-shift-n", Create, Some("Welcome")),
        KeyBinding::new("ctrl-o", Open, Some("Welcome")),
        KeyBinding::new("ctrl-shift-o", Import, Some("Welcome")),
        KeyBinding::new("ctrl-shift-l", Theme, Some("Welcome")),
        KeyBinding::new("ctrl-e", Example, Some("Welcome")),
        KeyBinding::new("ctrl-alt-b", crate::studio::ShowBackups, Some("Welcome")),
        KeyBinding::new("ctrl-q", Quit, Some("Welcome")),
        KeyBinding::new("ctrl-w", Quit, Some("Welcome")),
    ]);
}

impl Desktop {
    fn show_keys(&self, w: &mut Window, cx: &mut Context<Self>) {
        let owner = cx.weak_entity();
        crate::studio::shortcuts::dialog(&self.prefs, w, cx, move |keys, cx| {
            _ = owner.update(cx, |s, cx| {
                s.prefs.shortcuts = std::sync::Arc::new(keys);
                crate::studio::shortcuts::install(&mut s.prefs, cx);
                s.writer.save(&s.prefs, cx);
                cx.notify();
            });
        });
    }

    fn theme(&mut self, cx: &mut Context<Self>) {
        self.prefs.dark = !self.prefs.dark;
        theme::apply(&self.prefs, cx);
        self.writer.save(&self.prefs, cx);
        cx.notify();
    }

    fn story_actions(&self, narrow: bool, tight: bool, cx: &Context<Self>) -> AnyElement {
        let action = |id, symbol, text, shortcut, action| {
            Button::new(id)
                .when(!tight, |b| b.large())
                .h(rems(if tight { 2.65 } else { 3.1 }))
                .when(!narrow && !tight, |button| button.flex_1())
                .when(narrow, |button| button.flex_none().w_full())
                .icon(icon(symbol).size_5())
                .label(text)
                .disabled(self.loading)
                .tooltip(shortcut)
                .on_click(cx.listener(move |this, _, w, cx| this.choose(action, w, cx)))
        };
        div()
            .flex()
            .flex_none()
            .items_stretch()
            .gap(rems(if tight { 0.45 } else { 0.75 }))
            .when(narrow, |row| row.flex_col())
            .child(
                action(
                    "new-story",
                    "plus",
                    "Nueva historia",
                    "Crear una historia · Ctrl+N",
                    Operation::New,
                )
                .primary(),
            )
            .child(
                action(
                    "open-story",
                    "folder-open",
                    "Abrir historia",
                    "Abrir un proyecto .lun · Ctrl+O",
                    Operation::Open,
                )
                .outline(),
            )
            .into_any_element()
    }

    fn example(&self, compact: bool, short: bool, cx: &Context<Self>) -> AnyElement {
        let t = cx.theme();
        let title = "La última marea";
        let story = "Vera vuelve a la isla y ve encenderse un faro que llevaba años a oscuras.";
        let cover = if short {
            3.1
        } else if compact {
            3.7
        } else {
            5.1
        };
        v_flex()
            .flex_none()
            .gap(rems(if short { 0.4 } else { 0.75 }))
            .child(
                h_flex()
                    .gap_2()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.muted_foreground)
                    .child("Explora una historia de ejemplo"),
            )
            .child(
                Button::new("example")
                    .ghost()
                    .w_full()
                    .h(rems(cover * 1.4 + if short { 1.5 } else { 2.3 }))
                    .disabled(self.loading)
                    .accessibility_label("Explorar La última marea")
                    .tooltip("Abrir la historia de ejemplo · Ctrl+E")
                    .rounded_lg()
                    .px_0()
                    .child(
                        h_flex()
                            .w_full()
                            .gap(rems(if compact { 0.85 } else { 1.35 }))
                            .child(
                                div()
                                    .w(rems(cover))
                                    .h(rems(cover * 1.4))
                                    .rounded_md()
                                    .shadow_sm()
                                    .flex_none()
                                    .overflow_hidden()
                                    .child(img("marea.svg").size_full()),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .font_family(theme::PROSE)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_size(rems(if compact { 1.23 } else { 1.5 }))
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .font_weight(FontWeight::NORMAL)
                                            .whitespace_normal()
                                            .text_sm()
                                            .line_height(rems(1.35))
                                            .text_color(t.muted_foreground)
                                            .line_clamp(if short { 2 } else { 3 })
                                            .child(story),
                                    ),
                            )
                            .child(icon("arrow-right").size_5().text_color(t.primary)),
                    )
                    .on_click(cx.listener(|s, _, w, cx| s.launch(Launch::Example, w, cx))),
            )
            .into_any_element()
    }

    pub(super) fn refresh_dates(&mut self, cx: &mut Context<Self>) {
        // A project can live on a sleeping or disconnected drive. Render the
        // shelf immediately and discard metadata from a previous visit.
        self.modified.clear();
        if self.prefs.recent.is_empty() {
            return;
        }
        let visit = self.visits;
        let library = std::sync::Arc::clone(&self.library);
        let paths = self.prefs.recent.clone();
        let job = cx.background_spawn(async move {
            paths
                .into_iter()
                .filter_map(|path| {
                    let time = jiff::Timestamp::try_from(library.modified(&path)?).ok()?;
                    Some((path, time))
                })
                .collect()
        });
        cx.spawn(async move |this, cx| {
            let times = job.await;
            _ = this.update(cx, |s, cx| {
                if s.visits == visit && s.studio.is_none() {
                    s.modified = times;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn recent(
        &self,
        ix: usize,
        dense: bool,
        row_height: f32,
        narrow: bool,
        now: &jiff::Zoned,
        cx: &Context<Self>,
    ) -> AnyElement {
        let path = self.prefs.recent[ix].clone();
        let place = self.prefs.bookmark(&path);
        let title = place.map_or_else(
            || {
                path.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            },
            |b| b.title.clone(),
        );
        let detail = place.map_or_else(
            || "Proyecto de Lunita".to_owned(),
            |b| word_progress(b.words, b.goal as usize),
        );
        let modified = self.modified.get(&path);
        let date = modified.map(|time| crate::dates::recent(*time, now));
        let detail = match &date {
            Some(label) if narrow => format!("{label} · {detail}"),
            _ => detail,
        };
        let mut path_label = path.display().to_string();
        if let Some(time) = modified {
            let local = crate::dates::snapshot(time.as_second(), now);
            path_label = format!("{local} · {path_label}");
        }
        let remove = path.clone();
        let t = cx.theme();
        h_flex()
            .group("recent-row")
            .w_full()
            .flex_none()
            .gap_1()
            .child(
                Button::new(("recent", ix))
                    .ghost()
                    .flex_1()
                    .min_w_0()
                    .h(rems(row_height))
                    .accessibility_label(format!("Continuar {title}"))
                    .tooltip(path_label)
                    .disabled(self.loading)
                    .child(
                        h_flex()
                            .gap_4()
                            .w_full()
                            .child(
                                icon("book-open")
                                    .size(rems(if dense { 1.16 } else { 1.31 }))
                                    .flex_none()
                                    .text_color(t.muted_foreground),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap(rems(if dense { 0.08 } else { 0.25 }))
                                    .child(
                                        div()
                                            .w_full()
                                            .truncate()
                                            .font_family(theme::PROSE)
                                            .text_size(rems(if dense { 1.15 } else { 1.26 }))
                                            .font_weight(FontWeight::NORMAL)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .truncate()
                                            .text_size(rems(0.82))
                                            .font_weight(FontWeight::NORMAL)
                                            .text_color(t.muted_foreground)
                                            .child(detail),
                                    ),
                            )
                            .when_some(date.filter(|_| !narrow), |row, label| {
                                row.child(
                                    div()
                                        .id(("modified", ix))
                                        .flex_none()
                                        .role(Role::Label)
                                        .aria_label(label.clone())
                                        .test_support()
                                        .text_size(rems(0.82))
                                        .font_weight(FontWeight::NORMAL)
                                        .text_color(t.muted_foreground)
                                        .child(label),
                                )
                            }),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.launch(Launch::Recent(path.clone()), w, cx)
                    })),
            )
            .child(
                tool(
                    ("forget", ix),
                    "x",
                    "Quitar de Recientes y conservar el archivo",
                )
                .opacity(0.)
                .group_hover("recent-row", |v| v.opacity(1.))
                .focus_visible(|v| v.opacity(1.))
                .disabled(self.loading)
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.prefs.forget(&remove);
                    s.modified.remove(&remove);
                    s.writer.save(&s.prefs, cx);
                    cx.notify();
                })),
            )
            .into_any_element()
    }
}
impl Desktop {
    fn shelf(&self, compact: bool, height: f32, narrow: bool, cx: &Context<Self>) -> AnyElement {
        let t = cx.theme();
        let short = height < 31.;
        let count = self.prefs.recent.len();
        if count == 0 {
            return self.example(compact, short, cx);
        }

        // Use whole rows so the last visible project is always actionable. At large
        // display scales the welcome page itself scrolls, avoiding nested lists.
        let now = jiff::Zoned::now();
        let dense = count >= 4;
        let row_height = if dense { 3.68 } else { 4.65 };
        let reserved = if !narrow && compact {
            21.5
        } else if compact {
            25.5
        } else {
            31.
        };
        let rows = ((height - reserved) / row_height).floor().max(2.);
        let scroll = !short && count as f32 > rows;
        v_flex()
            .flex_none()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.muted_foreground)
                    .child("Recientes")
                    .when(dense, |v| {
                        v.child(
                            div()
                                .rounded_full()
                                .px_1p5()
                                .text_size(tiny())
                                .bg(t.muted)
                                .text_color(t.muted_foreground)
                                .child(number(count)),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        Button::new("example")
                            .ghost()
                            .small()
                            .label("Abrir ejemplo")
                            .disabled(self.loading)
                            .tooltip("Abrir La última marea · Ctrl+E")
                            .on_click(cx.listener(|s, _, w, cx| s.launch(Launch::Example, w, cx))),
                    ),
            )
            .child(
                v_flex()
                    .flex_none()
                    .children(
                        (0..count).map(|i| self.recent(i, dense, row_height, narrow, &now, cx)),
                    )
                    .map(|list| {
                        if scroll {
                            list.max_h(rems(rows * row_height))
                                .pr_3()
                                .overflow_y_scrollbar()
                                .id("recents")
                                .into_any_element()
                        } else {
                            list.into_any_element()
                        }
                    }),
            )
            .into_any_element()
    }

    pub(super) fn welcome(&mut self, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let vp = crate::widgets::content_size(w);
        let width = vp.width / w.rem_size();
        let chrome = matches!(w.window_decorations(), gpui_kit::Decorations::Client { .. })
            || cfg!(target_os = "macos");
        let inset = if chrome {
            gpui_kit::component::TITLE_BAR_HEIGHT
        } else {
            gpui_kit::px(0.)
        };
        let height = (vp.height - inset) / w.rem_size();
        // The illustrated frontispiece belongs to first use. Once there is a
        // shelf, put the stories first and skip decoding the painting entirely.
        let shelf = !self.prefs.recent.is_empty() && self.form.is_none();
        let show_art = !shelf && width >= 54. && height >= 30.;
        let art_width = if show_art {
            (width * 0.305).min(height * 0.521).min(26.)
        } else {
            0.
        };
        let gutter = if show_art {
            (width * 0.069).min(7.5)
        } else {
            0.
        };
        let side = width - art_width - gutter;
        let compact = side < 37. || height < 35. || (shelf && self.prefs.recent.len() >= 4);
        let short = height < 31.;
        let fitted_height = w.rem_size() * art_width * 1.5 * w.scale_factor();
        let art = if fitted_height > gpui_kit::px(1020.) {
            "nocturno.jpg"
        } else {
            "nocturno-small.jpg"
        };
        let visible = show_art.then_some(art);
        if self.illustration != visible {
            self.release_art(w, cx);
            self.illustration = visible;
        }
        let t = cx.theme();
        let margin = if width < 31. {
            1.25
        } else if width < 54. {
            2.4
        } else {
            3.
        };
        let inner = (side - 2. * margin).min(if shelf { 45.5 } else { 34.5 });
        let narrow = inner < 27.;
        let body = v_flex().w_full().h_full().min_w_0().items_center().child(
            v_flex()
                .w(rems(inner))
                .min_h_full()
                .flex_none()
                .justify_center()
                .py(rems(if height < 15. {
                    0.5
                } else if short {
                    0.8
                } else if compact {
                    1.25
                } else {
                    2.3
                }))
                .child(
                    h_flex()
                        .w_full()
                        .flex_none()
                        .gap_3()
                        .child(
                            icon("moon-star")
                                .size(rems(if compact { 1.6 } else { 1.82 }))
                                .text_color(t.primary),
                        )
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(rems(1.12))
                                .child("Lunita Studio"),
                        )
                        .child(div().flex_1())
                        .child(
                            tool(
                                "home-theme",
                                if self.prefs.dark { "sun" } else { "moon" },
                                "Cambiar tema · Ctrl+Mayús+L",
                            )
                            .on_click(cx.listener(|s, _, _, cx| s.theme(cx))),
                        ),
                )
                .map(|v| {
                    if let Some(form) = &self.form {
                        return v.child(form.clone());
                    }
                    v.child(
                        v_flex()
                            .w_full()
                            .flex_none()
                            .mt(rems(if short {
                                0.95
                            } else if compact {
                                1.75
                            } else {
                                3.8
                            }))
                            .gap(rems(if short {
                                0.75
                            } else if compact {
                                1.
                            } else {
                                1.58
                            }))
                            .child(
                                div()
                                    .flex()
                                    .w_full()
                                    .gap_4()
                                    .when(shelf && inner >= 41., |v| {
                                        v.flex_row().items_center().justify_between()
                                    })
                                    .when(!shelf || inner < 41., |v| v.flex_col().items_stretch())
                                    .child(
                                        h_flex()
                                            .font_family(theme::PROSE)
                                            .text_size(rems(
                                                (inner / if shelf { 7.6 } else { 10.55 }).min(
                                                    if short {
                                                        2.16
                                                    } else if shelf {
                                                        2.37
                                                    } else {
                                                        2.94
                                                    },
                                                ),
                                            ))
                                            .when(shelf, |title| title.child("Tus historias"))
                                            .when(!shelf, |title| {
                                                title.child("¿Qué escribimos ").child(
                                                    div()
                                                        .ml(rems(0.06))
                                                        .italic()
                                                        .text_color(t.primary)
                                                        .child("hoy?"),
                                                )
                                            }),
                                    )
                                    .child(self.story_actions(narrow, height < 19. || shelf, cx)),
                            )
                            .when_some(self.error.clone(), |v, err| {
                                v.child(
                                    h_flex()
                                        .gap_2()
                                        .text_sm()
                                        .text_color(t.danger)
                                        .child(icon("circle-alert"))
                                        .child(div().flex_1().min_w_0().child(err))
                                        .child(
                                            tool("dismiss-error", "x", "Cerrar aviso").on_click(
                                                cx.listener(|s, _, _, cx| {
                                                    s.error = None;
                                                    cx.notify();
                                                }),
                                            ),
                                        ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .w_full()
                            .h_px()
                            .flex_none()
                            .bg(t.border)
                            .my(rems(if short {
                                0.68
                            } else if compact {
                                1.35
                            } else {
                                2.35
                            })),
                    )
                    .child(self.shelf(compact, height, inner < 27., cx))
                    .child(
                        h_flex()
                            .w_full()
                            .mt(rems(if short {
                                0.8
                            } else if compact {
                                1.2
                            } else {
                                2.2
                            }))
                            .flex_none()
                            .child(
                                Button::new("import-story")
                                    .ghost()
                                    .icon(icon("file-input"))
                                    .label("Importar manuscrito")
                                    .disabled(self.loading)
                                    .tooltip("Importar un archivo · Ctrl+Mayús+O")
                                    .on_click(cx.listener(|s, _, w, cx| {
                                        s.choose(Operation::Import, w, cx)
                                    })),
                            )
                            .child(div().flex_1())
                            .when(!self.loading, |v| {
                                v.child(
                                    Button::new("home-backups")
                                        .ghost()
                                        .icon(icon("database-backup"))
                                        .when(!narrow && inner > 26., |b| {
                                            b.label(if inner >= 33. {
                                                "Copias de seguridad"
                                            } else {
                                                "Copias"
                                            })
                                        })
                                        .tooltip("Copias de seguridad · Ctrl+Alt+B")
                                        .accessibility_label("Copias de seguridad")
                                        .on_click(cx.listener(|s, _, w, cx| s.show_backups(w, cx))),
                                )
                            })
                            .when(!self.loading, |v| {
                                v.child(
                                    Button::new("home-keys")
                                        .ghost()
                                        .icon(icon("keyboard"))
                                        .when(!narrow, |b| b.label("Atajos"))
                                        .accessibility_label("Atajos de teclado")
                                        .tooltip("Atajos de teclado · F1")
                                        .on_click(cx.listener(|s, _, w, cx| s.show_keys(w, cx))),
                                )
                            })
                            .when(self.loading, |v| {
                                v.child(
                                    div()
                                        .text_color(t.muted_foreground)
                                        .text_sm()
                                        .child("Abriendo…"),
                                )
                            }),
                    )
                }),
        );
        let body = body
            .overflow_y_scrollbar()
            .id(("welcome-content", self.visits));
        let body = if self.prefs.reduced_motion {
            body.into_any_element()
        } else {
            body.with_animation(
                ("welcome", self.visits),
                Animation::new(Duration::from_millis(230)).with_easing(ease_out_quint()),
                |el, t| el.opacity(0.6 + 0.4 * t),
            )
            .into_any_element()
        };
        h_flex()
            .id("welcome")
            .relative()
            .size_full()
            .items_stretch()
            .bg(t.background)
            .text_color(t.foreground)
            .font_family(theme::UI)
            .track_focus(&self.focus)
            .key_context("Welcome")
            .on_action(cx.listener(|s, _: &crate::studio::ShowKeys, w, cx| s.show_keys(w, cx)))
            .on_action(
                cx.listener(|s, _: &crate::studio::ShowBackups, w, cx| s.show_backups(w, cx)),
            )
            .on_action(cx.listener(|s, _: &CancelStory, w, cx| s.cancel_form(w, cx)))
            .on_action(cx.listener(|s, _: &Create, w, cx| s.choose(Operation::New, w, cx)))
            .on_action(cx.listener(|s, _: &Open, w, cx| s.choose(Operation::Open, w, cx)))
            .on_action(cx.listener(|s, _: &Import, w, cx| s.choose(Operation::Import, w, cx)))
            .on_action(cx.listener(|s, _: &Theme, _, cx| s.theme(cx)))
            .on_action(cx.listener(|s, _: &Example, w, cx| s.launch(Launch::Example, w, cx)))
            .on_action(cx.listener(|s, _: &Quit, w, _| {
                if !s.loading {
                    w.remove_window();
                }
            }))
            .on_drop(cx.listener(|s, paths: &ExternalPaths, w, cx| {
                if let [path] = paths.0.as_slice() {
                    s.launch(Launch::Recent(path.clone()), w, cx);
                } else {
                    s.error = Some("Arrastra un solo archivo .lun.".into());
                    cx.notify();
                }
            }))
            .justify_center()
            .when(show_art, |v| {
                v.child(
                    v_flex()
                        .h_full()
                        .justify_center()
                        .pt(inset)
                        .flex_none()
                        .mr(rems(gutter))
                        .child(
                            div()
                                .id("frontispiece")
                                .test_support()
                                .w(rems(art_width))
                                .h(rems(art_width * 1.5))
                                .rounded_lg()
                                .shadow_lg()
                                .overflow_hidden()
                                .bg(t.sidebar)
                                .child(img(art).size_full().object_fit(ObjectFit::Cover)),
                        ),
                )
            })
            .child(
                div()
                    .w(rems(inner + 1.))
                    .flex_none()
                    .min_w_0()
                    .h_full()
                    .pt(inset)
                    .child(body),
            )
            .when(chrome, |v| {
                v.child(
                    div().absolute().top_0().left_0().w_full().child(
                        gpui_kit::component::TitleBar::new()
                            .bg(gpui_kit::transparent_black())
                            .border_b_0()
                            .when(!cfg!(target_os = "macos"), |bar| bar.pl_0())
                            .on_close_window(cx.listener(|s, _, w, _| {
                                if !s.loading {
                                    w.remove_window();
                                }
                            })),
                    ),
                )
            })
            .into_any_element()
    }
}
