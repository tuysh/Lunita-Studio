//! Keep editing tools close to the page and project controls above all views.
use super::{
    Studio,
    panels::{Panels, Side, inspector_surface},
    plan::Mode,
    selection::character_label,
};
use crate::{editor::Command, theme, widgets::*};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, Div, ElementId, Focusable, FontWeight, Hsla, Role,
    TestSupportExt as _, Window,
    component::{
        ActiveTheme, Disableable, Selectable, Sizable,
        button::{Button, ButtonVariants},
        h_flex,
        menu::{DropdownMenu, PopupMenuItem},
        popover::Popover,
        v_flex,
    },
    div, ease_out_quint,
    prelude::*,
    rems,
};
use lunita_application::{Preferences, SaveState, Typeface};
use lunita_domain::Mark;
use std::time::Duration;

fn view_button(id: impl Into<ElementId>, symbol: &str, label: &'static str, color: Hsla) -> Button {
    Button::new(id)
        .ghost()
        .p_0()
        .w(rems(4.05))
        .h(rems(3.32))
        .flex_none()
        .child(
            v_flex()
                .items_center()
                .gap_1()
                .text_color(color)
                .child(icon(symbol).size(rems(1.33)))
                .child(
                    div()
                        .text_size(rems(0.74))
                        .font_weight(FontWeight::MEDIUM)
                        .child(label),
                ),
        )
}

// TitleBar puts the Linux controls before its children. Measure only the
// buttons it actually draws, using its fixed pixel width at the current scale.
fn left_controls(w: &Window, cx: &gpui_kit::App) -> f32 {
    if !cfg!(target_os = "linux")
        || !matches!(w.window_decorations(), gpui_kit::Decorations::Client { .. })
    {
        return 0.;
    }
    let Some(layout) = cx.button_layout() else {
        return 0.;
    };
    let supported = w.window_controls();
    let count = layout
        .left
        .into_iter()
        .flatten()
        .filter(|button| match button {
            gpui_kit::WindowButton::Minimize => supported.minimize,
            gpui_kit::WindowButton::Maximize => supported.maximize,
            gpui_kit::WindowButton::Close => true,
        })
        .count();
    gpui_kit::component::TITLE_BAR_HEIGHT * count as f32 / w.rem_size()
}

struct Header {
    inset: f32,
    rail_space: f32,
    index_space: Option<f32>,
    home_in_rail: bool,
}

impl Header {
    fn layout(rail: f32, index: Option<f32>, controls: f32, fullscreen: bool) -> Self {
        // Center a short group (e.g. elementary OS's close button) over
        // the rail. Longer groups consume part of the project header too.
        let inset = if controls > 0. {
            ((rail - controls) / 2.).max(0.)
        } else {
            0.
        };
        // GPUI adds this space after the Linux buttons in fullscreen.
        let start = inset + controls + if fullscreen { 0.75 } else { 0. };
        Self {
            inset,
            rail_space: (rail - start).max(0.),
            index_space: index.map(|width| width - (start - rail).max(0.)),
            home_in_rail: rail > 0. && controls == 0.,
        }
    }
}

const FORMATS: [(Mark, &str, &str, &str); 5] = [
    (Mark::Bold, "bold", "Negrita", "Negrita · Ctrl+B"),
    (Mark::Italic, "italic", "Cursiva", "Cursiva · Ctrl+I"),
    (
        Mark::Underline,
        "underline",
        "Subrayado",
        "Subrayado · Ctrl+U",
    ),
    (Mark::Strike, "strikethrough", "Tachado", "Tachado"),
    (Mark::Highlight, "highlighter", "Resaltar", "Resaltar"),
];

impl Studio {
    pub(super) fn focus_content(&self, w: &mut Window, cx: &mut Context<Self>) {
        if super::trash::list_view(self.book.read(cx)) {
            self.trash.focus.focus(w, cx);
        } else if self.in_trash(cx) || self.plan.mode == Mode::Write || self.focus_mode {
            self.editor.focus_handle(cx).focus(w, cx);
        } else {
            self.plan.focus.focus(w, cx);
        }
    }
    pub(super) fn preference(
        &mut self,
        cx: &mut Context<Self>,
        update: impl FnOnce(&mut Preferences),
    ) {
        let before = (self.prefs.dark, self.prefs.reduced_motion, self.prefs.scale);
        update(&mut self.prefs);
        if before != (self.prefs.dark, self.prefs.reduced_motion, self.prefs.scale) {
            theme::apply(&self.prefs, cx);
        }
        self.editor.update(cx, |e, cx| e.configure(&self.prefs, cx));
        if let Some(split) = &self.split {
            split.other.update(cx, |e, cx| e.configure(&self.prefs, cx));
        }
        self.save_preferences(cx);
        cx.notify();
    }
    pub(super) fn adjust_size(&mut self, delta: i8, cx: &mut Context<Self>) {
        self.preference(cx, |p| {
            p.font_size = p.font_size.saturating_add_signed(delta).clamp(12, 38)
        });
    }

    pub(super) fn quick_prefs(&self, in_rail: bool, cx: &Context<Self>) -> AnyElement {
        let owner = cx.weak_entity();
        let p = &self.prefs;
        let (dark, steady, typewriter, scale) = (p.dark, p.reduced_motion, p.typewriter, p.scale);
        let (spelling, automatic) = (p.spelling, p.autocorrect);
        let show_bar = p.view_bar;
        let review_label = self.tip(super::ReviewSpelling);
        let can_review = !self.in_trash(cx) && !self.editor.read(cx).read_only(cx);
        let button = if in_rail {
            view_button(
                "settings",
                "settings",
                "Ajustes",
                cx.theme().muted_foreground,
            )
            .accessibility_label("Preferencias")
            .tooltip("Preferencias")
        } else {
            tool("settings", "settings", "Preferencias")
        };
        button
            .dropdown_menu(move |mut m, w, _| {
                let toggle = |label, checked, f: fn(&mut Preferences)| {
                    let owner = owner.clone();
                    PopupMenuItem::new(label)
                        .checked(checked)
                        .on_click(move |_, _, cx| {
                            _ = owner.update(cx, |s, cx| s.preference(cx, f));
                        })
                };
                let bar = owner.clone();
                let commands = owner.clone();
                let keys = owner.clone();
                let review = owner.clone();
                m = fit_menu(m, w)
                    .item(
                        PopupMenuItem::new("Acceso rápido")
                            .icon(icon("list"))
                            .action(Box::new(super::ShowCommands))
                            .on_click(move |_, w, cx| {
                                _ = commands.update(cx, |s, cx| s.palette(false, w, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Atajos de teclado · F1")
                            .icon(icon("keyboard"))
                            .on_click(move |_, w, cx| {
                                _ = keys.update(cx, |s, cx| s.shortcuts(w, cx));
                            }),
                    )
                    .separator()
                    .label("Escritura")
                    .item(toggle("Tema oscuro", dark, |p| p.dark = !p.dark))
                    .item(
                        PopupMenuItem::new("Barra de vistas")
                            .checked(show_bar)
                            .on_click(move |_, w, cx| {
                                _ = bar.update(cx, |s, cx| {
                                    s.preference(cx, |p| p.view_bar = !p.view_bar);
                                    // This action relocates its own trigger. Send keyboard
                                    // focus back to the page before the old bar disappears.
                                    s.focus_content(w, cx);
                                });
                            }),
                    )
                    .item(toggle("Máquina de escribir", typewriter, |p| {
                        p.typewriter = !p.typewriter
                    }))
                    .item(toggle("Reducir movimiento", steady, |p| {
                        p.reduced_motion = !p.reduced_motion
                    }))
                    .separator()
                    .label("Ortografía · Español")
                    .item(
                        PopupMenuItem::new(review_label.clone())
                            .icon(icon("spell-check"))
                            .disabled(!can_review)
                            .on_click(move |_, w, cx| {
                                _ = review.update(cx, |s, cx| s.review_step(true, w, cx));
                            }),
                    )
                    .item(toggle("Subrayar al escribir", spelling, |p| {
                        p.spelling = !p.spelling
                    }))
                    .item(toggle("Autocorregir al escribir", automatic, |p| {
                        p.autocorrect = !p.autocorrect
                    }))
                    .separator()
                    .label("Tamaño de la interfaz");
                for percent in [90, 100, 110, 125, 150, 175, 200] {
                    let owner = owner.clone();
                    let factor = percent as f32 / 100.;
                    m = m.item(
                        PopupMenuItem::new(format!("{percent} %"))
                            .checked(scale == factor)
                            .on_click(move |_, _, cx| {
                                _ = owner
                                    .update(cx, |s, cx| s.preference(cx, |p| p.scale = factor));
                            }),
                    );
                }
                m
            })
            .into_any_element()
    }

    fn view_menu(&self, space: f32, panels: Panels, cx: &Context<Self>) -> AnyElement {
        let owner = cx.weak_entity();
        let writing = self.plan.mode == Mode::Write;
        let split = self.split.is_some();
        let continuous = self.continuous.is_some();
        let mode = self.plan.mode;
        let label = match mode {
            Mode::Write if split => "Dividida",
            Mode::Write if continuous => "Continua",
            _ => mode.label(),
        };
        Button::new("view")
            .ghost()
            .accessibility_label("Vista y paneles")
            .tooltip("Cambiar de vista")
            .when(space > 26., |b| {
                b.child(div().text_size(rems(0.96)).child(label))
                    .child(icon("chevron-down").size_3p5())
            })
            .when(space <= 26., |b| b.icon(icon("panels-top-left")))
            .dropdown_menu(move |mut m, w, _| {
                let layout =
                    |label,
                     symbol,
                     checked,
                     action: fn(&mut Self, &mut Window, &mut Context<Self>)| {
                        let owner = owner.clone();
                        PopupMenuItem::new(label)
                            .icon(icon(symbol))
                            .checked(checked)
                            .on_click(move |_, w, cx| {
                                _ = owner.update(cx, |s, cx| action(s, w, cx));
                            })
                    };
                m = fit_menu(m, w).check_side(gpui_kit::component::Side::Right);
                for (target, symbol, name) in Mode::ALL {
                    let action: Box<dyn gpui_kit::Action> = match target {
                        Mode::Write => Box::new(super::Write),
                        Mode::Cards => Box::new(super::Cards),
                        Mode::Outline => Box::new(super::Outline),
                        Mode::Atlas => Box::new(super::OpenAtlas),
                    };
                    m = m.item(
                        PopupMenuItem::new(name)
                            .icon(icon(symbol))
                            .checked(mode == target)
                            .action(action),
                    );
                }
                m = m
                    .separator()
                    .item(layout(
                        "Una escena",
                        "file-text",
                        writing && !continuous && !split,
                        |s, w, cx| {
                            s.split_on_load = false;
                            s.stop_split(w, cx);
                            s.stop_continuous(cx);
                            s.mode(Mode::Write, w, cx);
                        },
                    ))
                    .item(
                        layout(
                            "Escritura continua",
                            "book-open-text",
                            writing && continuous,
                            |s, w, cx| {
                                if s.continuous.is_none() {
                                    s.toggle_continuous(w, cx);
                                } else {
                                    s.mode(Mode::Write, w, cx);
                                }
                            },
                        )
                        .action(Box::new(super::ToggleContinuous)),
                    )
                    .item(
                        layout(
                            "Editor dividido",
                            "columns-2",
                            writing && split,
                            |s, w, cx| {
                                if s.split.is_none() {
                                    s.toggle_split(w, cx);
                                } else {
                                    s.mode(Mode::Write, w, cx);
                                }
                            },
                        )
                        .action(Box::new(super::ToggleSplit)),
                    )
                    .separator()
                    .item(
                        layout("Concentración", "focus", false, Self::composition)
                            .action(Box::new(super::FocusMode)),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new("Ir a un documento")
                            .icon(icon("file-text"))
                            .action(Box::new(super::GoToDocument)),
                    )
                    .item(
                        PopupMenuItem::new("Escena anterior")
                            .icon(icon("chevron-left"))
                            .action(Box::new(super::PreviousScene)),
                    )
                    .item(
                        PopupMenuItem::new("Escena siguiente")
                            .icon(icon("chevron-right"))
                            .action(Box::new(super::NextScene)),
                    )
                    .item(
                        PopupMenuItem::new("Comentarios")
                            .icon(icon("message-square-text"))
                            .action(Box::new(super::ShowComments)),
                    );
                if space <= 28. || mode == Mode::Atlas {
                    m = m
                        .separator()
                        .item(
                            PopupMenuItem::new("Panel del proyecto")
                                .icon(icon("panel-left"))
                                .checked(panels.left)
                                .action(Box::new(super::ToggleBinder)),
                        )
                        .item(
                            PopupMenuItem::new("Inspector")
                                .icon(icon("panel-right"))
                                .checked(panels.right)
                                .action(Box::new(super::ToggleInspector)),
                        );
                }
                if space <= 25. {
                    m = m.separator().item(
                        PopupMenuItem::new("Buscar en el proyecto")
                            .icon(icon("search"))
                            .action(Box::new(super::QuickSearch)),
                    );
                }
                m
            })
            .into_any_element()
    }

    fn view_bar(&self, width: f32, cx: &Context<Self>) -> impl IntoElement {
        let t = cx.theme();
        let trash = self.in_trash(cx);
        let mut rail = v_flex()
            .id("view-bar")
            .role(Role::Group)
            .aria_label("Vistas de la historia")
            .test_support()
            .flex_none()
            .h_full()
            .items_center()
            .w(rems(width))
            .pt(rems(2.15))
            .pb(rems(0.72))
            .gap(rems(0.55))
            .bg(t.sidebar)
            .border_r_1()
            .border_color(t.border);
        for (index, (mode, symbol, label)) in Mode::ALL.into_iter().enumerate() {
            let active = !trash && self.plan.mode == mode;
            let tip = match mode {
                Mode::Write => self.tip(super::Write),
                Mode::Cards => self.tip(super::Cards),
                Mode::Outline => self.tip(super::Outline),
                Mode::Atlas => self.tip(super::OpenAtlas),
            };
            let color = if active {
                t.sidebar_accent_foreground
            } else {
                t.muted_foreground
            };
            rail = rail.child(
                h_flex()
                    .relative()
                    .w_full()
                    .justify_center()
                    .flex_none()
                    .when(active, |v| {
                        v.child(
                            div()
                                .absolute()
                                .left_0()
                                .top_2()
                                .bottom_2()
                                .w(rems(0.17))
                                .rounded_full()
                                .bg(t.primary),
                        )
                    })
                    .child(
                        view_button(("mode", index), symbol, label, color)
                            .when(active, |b| b.bg(t.sidebar_accent))
                            .accessibility_label(label)
                            .tooltip(if trash {
                                format!("Volver al proyecto · {tip}")
                            } else {
                                tip
                            })
                            .aria_selected(active)
                            .on_click(cx.listener(move |s, _, w, cx| {
                                if active {
                                    s.focus_content(w, cx);
                                } else {
                                    s.open_view(mode, w, cx);
                                }
                            })),
                    ),
            );
        }
        rail.child(div().flex_1()).child(self.quick_prefs(true, cx))
    }

    fn home_link(&self, cx: &Context<Self>) -> Button {
        Button::new("return-home")
            .ghost()
            .p_0()
            .size(rems(2.18))
            .accessibility_label("Volver a Inicio")
            .tooltip(self.tip(super::ReturnHome))
            .child(
                icon("moon-star")
                    .size(rems(1.5))
                    .text_color(cx.theme().primary),
            )
            .on_click(cx.listener(|s, _, w, cx| s.home(w, cx)))
    }

    pub(super) fn top(&self, w: &Window, panels: Panels, cx: &Context<Self>) -> AnyElement {
        let space = title_width(w);
        let trash = self.in_trash(cx);
        let t = cx.theme();
        let atlas = self.plan.mode == Mode::Atlas;
        let height = content_size(w).height / w.rem_size();
        let bar = gpui_kit::component::TitleBar::new()
            .bg(t.background)
            .when(!cfg!(target_os = "macos"), |bar| bar.pl_0())
            .border_color(t.border)
            .on_close_window(cx.listener(|s, _, w, cx| s.quit(w, cx)));
        if self.focus_mode {
            // Keep the page fixed while writing. At the end of the fade the
            // buttons leave the focus and hit-test trees as well as the screen.
            let hidden =
                self.controls_hidden && !matches!(self.book.read(cx).state(), SaveState::Error(_));
            let strip = div()
                .id("focus-strip")
                .role(Role::Group)
                .aria_label("Concentración")
                .test_support()
                .h(rems(2.85))
                .w_full()
                .flex_none();
            if hidden && self.prefs.reduced_motion {
                return strip.into_any_element();
            }
            let controls = bar.h(rems(2.85)).border_b_0().child(div().flex_1()).child(
                div().mr_3().child(
                    Button::new("escape")
                        .outline()
                        .icon(icon("minimize"))
                        .label(self.exit_focus_label())
                        .accessibility_label("Salir de concentración")
                        .tooltip("Salir de concentración · Esc")
                        .on_click(cx.listener(|s, _, w, cx| s.composition(w, cx))),
                ),
            );
            if self.prefs.reduced_motion {
                return strip.child(controls).into_any_element();
            }
            let animated = div().size_full().child(controls).with_animation(
                if hidden { "focus-hide" } else { "focus-show" },
                Animation::new(Duration::from_millis(if hidden { 185 } else { 120 }))
                    .with_easing(ease_out_quint()),
                move |v, t| {
                    if hidden && t >= 1. {
                        div().size_full()
                    } else {
                        v.opacity(if hidden { 1. - t } else { t })
                    }
                },
            );
            return strip.child(animated).into_any_element();
        }
        let index = panels.left && panels.drawer.is_none();
        let inspector = panels.right && panels.drawer.is_none();
        let rail = panels.bar_width > 0.;
        let header = Header::layout(
            panels.bar_width,
            index.then_some(self.prefs.left_width),
            left_controls(w, cx),
            cfg!(target_os = "linux") && w.is_fullscreen(),
        );
        let wide = space > 33.;
        let inline_home =
            wide && !header.home_in_rail && header.index_space.is_none_or(|width| width >= 8.3);
        let title_width = header.index_space.map_or((space * 0.26).min(18.), |width| {
            width - if inline_home { 8.3 } else { 5.95 }
        });
        let writing = !trash && self.plan.mode == Mode::Write;
        // Keep space for dragging the window even with a wide project panel.
        let available = space - panels.bar_width - header.index_space.unwrap_or(title_width + 7.);
        let show_labels = available >= 52.;
        let content = h_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .pr(rems(if wide { 1. } else { 0.35 }))
            .when(header.rail_space > 0., |v| {
                v.child(
                    h_flex()
                        .flex_none()
                        .h_full()
                        .w(rems(header.rail_space))
                        .justify_center()
                        .when(header.home_in_rail, |v| v.child(self.home_link(cx))),
                )
            })
            .child(
                h_flex()
                    .flex_none()
                    .h_full()
                    .gap_0p5()
                    .when_some(header.index_space, |v, width| v.w(rems(width)))
                    .px(rems(if wide { 0.85 } else { 0.38 }))
                    .when(inline_home, |v| v.child(self.home_link(cx)))
                    .child(self.project_menu(space, title_width, cx))
                    .when(index, |v| v.child(div().flex_1()))
                    .when(!atlas && (space > 20. || trash), |v| {
                        v.child(
                            tool(
                                "binder",
                                if index {
                                    "chevrons-left"
                                } else {
                                    "chevrons-right"
                                },
                                self.tip(super::ToggleBinder),
                            )
                            .aria_expanded(panels.left)
                            .on_click(cx.listener(|s, _, w, cx| s.toggle_panel(Side::Left, w, cx))),
                        )
                    }),
            )
            .when(index, |v| v.child(div().w(rems(0.95))))
            .when(!trash, |v| v.child(self.view_menu(space, panels, cx)))
            .when(trash, |v| v.child(self.trash_return(space, cx)))
            .child(div().flex_1().min_w_0())
            .child(
                h_flex()
                    .flex_none()
                    .gap(rems(if wide { 0.65 } else { 0.12 }))
                    .when(
                        !writing
                            && wide
                            && !matches!(self.book.read(cx).state(), SaveState::Error(_)),
                        |v| v.child(self.save_status(show_labels, cx)),
                    )
                    .when(!trash && available >= 41., |v| {
                        v.child(
                            tool("export", "book-up", self.tip(super::Compile))
                                .label("Exportar")
                                .disabled(self.files.active)
                                .on_click(cx.listener(|s, _, w, cx| {
                                    s.file_dialog(super::Operation::Compile, w, cx)
                                })),
                        )
                        .child(rule(cx))
                    })
                    .when(space > 25., |v| {
                        v.child(
                            tool("search", "search", self.tip(super::QuickSearch))
                                .when(show_labels, |b| b.label("Buscar"))
                                .on_click(
                                    cx.listener(|s, _, w, cx| s.find(super::Scope::Project, w, cx)),
                                ),
                        )
                    })
                    .when(writing, |v| v.child(self.typography(w, cx)))
                    .when(writing && available >= 35., |v| {
                        v.child(
                            tool("focus-mode", "focus", self.tip(super::FocusMode))
                                .on_click(cx.listener(|s, _, w, cx| s.composition(w, cx))),
                        )
                    })
                    .when(!trash && space > 28. && !atlas, |v| {
                        v.when(wide, |v| v.child(rule(cx))).child(
                            tool("inspector", "panel-right", self.tip(super::ToggleInspector))
                                .tooltip(format!(
                                    "Sinopsis, notas e historial · {}",
                                    self.tip(super::ToggleInspector)
                                ))
                                .selected(panels.right)
                                .aria_expanded(panels.right)
                                .on_click(
                                    cx.listener(|s, _, w, cx| s.toggle_panel(Side::Right, w, cx)),
                                ),
                        )
                    })
                    .when(!index && !rail, |v| v.child(self.quick_prefs(false, cx))),
            );
        // Keep the panel backgrounds anchored to the window, independent
        // of where the desktop places its window controls.
        div()
            .relative()
            .flex_none()
            .w_full()
            .child(
                h_flex()
                    .absolute()
                    .inset_0()
                    .when(rail, |v| {
                        v.child(
                            div()
                                .h_full()
                                .w(rems(panels.bar_width))
                                .bg(t.sidebar)
                                .when(header.rail_space > 0., |v| {
                                    v.border_r_1().border_color(t.border)
                                }),
                        )
                    })
                    .when(index, |v| {
                        v.child(
                            div()
                                .flex_none()
                                .h_full()
                                .w(rems(self.prefs.left_width))
                                .bg(t.sidebar)
                                .border_r_1()
                                .border_color(t.border),
                        )
                    })
                    .when(inspector, |v| {
                        v.child(div().flex_1())
                            .child(inspector_surface(cx).w(rems(self.prefs.right_width)))
                    }),
            )
            .child(
                bar.h(rems(title_height(height)))
                    .bg(gpui_kit::transparent_black())
                    .when(header.inset > 0., |bar| bar.pl(rems(header.inset)))
                    .border_b_0()
                    .child(content),
            )
            .into_any_element()
    }

    fn typefaces(&self, cx: &Context<Self>) -> AnyElement {
        let owner = cx.weak_entity();
        let face = self.prefs.typeface;
        Button::new("font")
            .ghost()
            .label(theme::family(face))
            .child(icon("chevron-down").size_3p5())
            .tooltip("Tipografía del editor")
            .dropdown_menu(move |mut menu, w, _| {
                for option in [Typeface::Serif, Typeface::Sans, Typeface::Mono] {
                    let owner = owner.clone();
                    menu = menu.item(
                        PopupMenuItem::new(theme::family(option))
                            .checked(face == option)
                            .on_click(move |_, _, cx| {
                                _ = owner
                                    .update(cx, |s, cx| s.preference(cx, |p| p.typeface = option));
                            }),
                    );
                }
                fit_menu(menu, w)
            })
            .into_any_element()
    }
    fn font_sizes(&self, cx: &Context<Self>) -> AnyElement {
        let owner = cx.weak_entity();
        let size = self.prefs.font_size;
        Button::new("font-size")
            .ghost()
            .label(size.to_string())
            .child(icon("chevron-down").size_3p5())
            .tooltip("Tamaño de la letra")
            .dropdown_menu(move |mut menu, w, _| {
                for value in [
                    12, 14, 16, 17, 18, 19, 20, 21, 22, 23, 24, 26, 28, 32, 36, 38,
                ] {
                    let owner = owner.clone();
                    menu = menu.item(
                        PopupMenuItem::new(value.to_string())
                            .checked(size == value)
                            .on_click(move |_, _, cx| {
                                _ = owner
                                    .update(cx, |s, cx| s.preference(cx, |p| p.font_size = value));
                            }),
                    );
                }
                fit_menu(menu, w)
            })
            .into_any_element()
    }
    fn spacing(&self, cx: &Context<Self>) -> AnyElement {
        let owner = cx.weak_entity();
        let spacing = self.prefs.line_spacing;
        tool("spacing", "list-chevrons-up-down", "Interlineado")
            .dropdown_menu(move |mut menu, w, _| {
                menu = menu.label("Interlineado");
                for value in [1.25, 1.4, 1.5, 1.65, 1.8, 2.] {
                    let owner = owner.clone();
                    menu = menu.item(
                        PopupMenuItem::new(format!("{value:.2}").replace('.', ","))
                            .checked(spacing == value)
                            .on_click(move |_, _, cx| {
                                _ = owner.update(cx, |s, cx| {
                                    s.preference(cx, |p| p.line_spacing = value)
                                });
                            }),
                    );
                }
                fit_menu(menu, w)
            })
            .into_any_element()
    }
    pub(super) fn pane_format(&self, cx: &Context<Self>) -> AnyElement {
        let editor = self.editor.downgrade();
        let draft = self.book.read(cx).current();
        let style = draft.map(|d| d.style()).unwrap_or_default();
        tool("pane-format", "type", "Formato de texto")
            .small()
            .disabled(self.editor.read(cx).read_only(cx) || draft.is_none())
            .dropdown_menu(move |mut menu, w, _| {
                for (mark, symbol, name, _) in FORMATS {
                    let editor = editor.clone();
                    menu = menu.item(
                        PopupMenuItem::new(name)
                            .icon(icon(symbol))
                            .checked(style.has(mark))
                            .on_click(move |_, w, cx| {
                                _ = editor
                                    .update(cx, |e, cx| e.command(Command::Toggle(mark), w, cx));
                            }),
                    );
                }
                fit_menu(menu, w)
            })
            .into_any_element()
    }
    fn typography(&self, w: &Window, cx: &Context<Self>) -> impl IntoElement {
        let owner = cx.weak_entity();
        Popover::new("type-popover")
            .anchor(gpui_kit::Anchor::TopRight)
            .boundary(content_bounds(w))
            .trigger(
                Button::new("typography")
                    .ghost()
                    .accessibility_label("Tipografía y formato")
                    .tooltip("Tipografía, formato y ortografía")
                    .child(div().text_size(rems(1.08)).child("Aa")),
            )
            .content(move |_, w, cx| {
                let panel = cx.weak_entity();
                owner
                    .update(cx, |s, cx| {
                        let size = s.prefs.font_size;
                        let short = content_size(w).height / w.rem_size() < 19.;
                        let mut row = h_flex().w_full().justify_between();
                        for (mark, symbol, _, hint) in FORMATS {
                            row = row.child(
                                s.edit_tool(Command::Toggle(mark), symbol, hint, cx).small(),
                            );
                        }
                        v_flex()
                            .id("text-style")
                            .test_support()
                            .role(Role::Group)
                            .aria_label("Tipografía y formato")
                            .w(rems(15.75))
                            .gap(rems(if short { 0.15 } else { 0.54 }))
                            .child(
                                h_flex()
                                    .w_full()
                                    .justify_between()
                                    .child(s.typefaces(cx))
                                    .child(s.spacing(cx)),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .justify_between()
                                    .child(
                                        tool("smaller", "minus", "Reducir letra · Ctrl+−")
                                            .disabled(size == 12)
                                            .on_click(
                                                cx.listener(|s, _, _, cx| s.adjust_size(-1, cx)),
                                            ),
                                    )
                                    .child(s.font_sizes(cx))
                                    .child(
                                        tool("larger", "plus", "Aumentar letra · Ctrl++")
                                            .disabled(size == 38)
                                            .on_click(
                                                cx.listener(|s, _, _, cx| s.adjust_size(1, cx)),
                                            ),
                                    )
                                    .child(rule(cx))
                                    .child(
                                        tool(
                                            "reset-zoom",
                                            "rotate-ccw",
                                            "Tamaño original · Ctrl+0",
                                        )
                                        .on_click(
                                            cx.listener(|s, _, _, cx| {
                                                s.preference(cx, |p| {
                                                    p.font_size = Preferences::default().font_size
                                                })
                                            }),
                                        ),
                                    ),
                            )
                            .child(div().w_full().h_px().bg(cx.theme().border))
                            .child(row)
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap_1()
                                    .child(
                                        s.edit_tool(
                                            Command::Undo,
                                            "undo-2",
                                            "Deshacer · Ctrl+Z",
                                            cx,
                                        )
                                        .small(),
                                    )
                                    .child(
                                        s.edit_tool(
                                            Command::Redo,
                                            "redo-2",
                                            "Rehacer · Ctrl+Mayús+Z",
                                            cx,
                                        )
                                        .small(),
                                    )
                                    .child(div().flex_1())
                                    .child(
                                        tool(
                                            "review-spelling",
                                            "spell-check",
                                            s.tip(super::ReviewSpelling),
                                        )
                                        .small()
                                        .selected(s.review.is_some())
                                        .disabled(s.editor.read(cx).read_only(cx))
                                        .label("Revisar")
                                        .on_click(
                                            cx.listener(move |s, _, w, cx| {
                                                _ = panel
                                                    .update(cx, |menu, cx| menu.dismiss(w, cx));
                                                if s.review.is_some() {
                                                    s.close_review(w, cx);
                                                } else {
                                                    s.review_step(true, w, cx);
                                                }
                                            }),
                                        ),
                                    ),
                            )
                            .into_any_element()
                    })
                    .unwrap_or_else(|_| div().into_any_element())
            })
    }

    fn save_status(&self, show_label: bool, cx: &Context<Self>) -> Button {
        let (symbol, label) = match self.book.read(cx).state() {
            SaveState::Saved if self.files.active => ("clock", "Procesando…"),
            SaveState::Saved => ("check", "Guardado"),
            SaveState::Modified => ("pencil", "Sin guardar"),
            SaveState::Saving => ("save", "Guardando…"),
            SaveState::Error(_) => ("circle-alert", "Reintentar"),
        };
        Button::new("save")
            .ghost()
            .accessibility_label(label)
            .child(icon(symbol).text_color(cx.theme().muted_foreground))
            .when(show_label, |b| {
                b.child(
                    div()
                        .text_size(rems(0.84))
                        .text_color(cx.theme().muted_foreground)
                        .child(label),
                )
            })
            .tooltip(format!(
                "{label} · {}\n{}",
                self.tip(super::Save),
                self.path.display()
            ))
            .on_click(cx.listener(|s, _, w, cx| s.save(w, cx)))
    }
    fn footer(&self, panels: Panels, small: bool, cx: &Context<Self>) -> AnyElement {
        let width = panels.center;
        let b = self.book.read(cx);
        let node = b.project().node(b.selected()).unwrap();
        let words = node.words;
        let chars = node.characters;
        let reading = words.div_ceil(220);
        let pane = self.split.as_ref().map(|p| p.active_left);
        let (before, after) = if pane.is_some() {
            (1., 1.)
        } else {
            let index = if panels.left && !panels.right && panels.drawer.is_none() {
                self.prefs.left_width + panels.bar_width
            } else {
                0.
            };
            let (left, right) = crate::editor::margins(width, self.prefs.font_size, index);
            (left - 0.38, right - 0.75)
        };
        let title_space = if width < 29. {
            0.
        } else {
            (width * 0.19).min(11.)
        };
        let room = width - before - after - if pane.is_some() { title_space + 3. } else { 0. };
        h_flex()
            .w_full()
            .h(rems(if small { 2.75 } else { 4.0 }))
            .pt(rems(if small { 0.25 } else { 0.65 }))
            .flex_none()
            .pl(rems(before))
            .pr(rems(after))
            .gap_2()
            .text_size(rems(0.84))
            .text_color(cx.theme().muted_foreground)
            .when_some(pane, |row, left| {
                row.child(
                    h_flex()
                        .id("active-pane")
                        .role(Role::Group)
                        .aria_label(format!(
                            "Panel activo {} · {}",
                            if left { 1 } else { 2 },
                            node.title
                        ))
                        .test_support()
                        .flex_none()
                        .gap_1p5()
                        .child(super::split::pane_number(left, true, cx))
                        .when(title_space > 0., |label| {
                            label.child(
                                div()
                                    .max_w(rems(title_space))
                                    .truncate()
                                    .text_color(cx.theme().sidebar_accent_foreground)
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(node.title.clone()),
                            )
                        }),
                )
                .child(rule(cx))
            })
            .child(
                if let Some((before, after)) = &self.editor.read(cx).recent_fix {
                    let title = format!("{before} → {after}");
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .overflow_hidden()
                        .child(
                            Button::new("undo-autocorrect")
                                .ghost()
                                .small()
                                .accessibility_label(format!(
                                    "Deshacer autocorrección de «{before}» a «{after}»"
                                ))
                                .tooltip("Deshacer autocorrección · Ctrl+Z")
                                .icon(icon("undo-2"))
                                .label("Deshacer")
                                .on_click(cx.listener(|s, _, w, cx| {
                                    s.editor.update(cx, |e, cx| e.command(Command::Undo, w, cx))
                                })),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(cx.theme().foreground)
                                .child(title),
                        )
                        .into_any_element()
                } else if let Some(stats) = &self.selection {
                    let wide = room >= if small { 48. } else { 43. };
                    let label = stats.label(words, wide);
                    h_flex()
                        .id("selection-stats")
                        .role(Role::Group)
                        .aria_label(format!("Selección, {}", stats.label(words, true)))
                        .test_support()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .overflow_hidden()
                        .child(
                            div()
                                .flex_none()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().primary)
                                .child("Selección"),
                        )
                        .child(div().truncate().min_w_0().child(label))
                        .into_any_element()
                } else {
                    let words_text = word_label(words);
                    let characters_text = character_label(chars);
                    h_flex()
                        .id("scene-stats")
                        .role(Role::Group)
                        .aria_label(format!("{words_text}, {characters_text}"))
                        .test_support()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .overflow_hidden()
                        .child(
                            Button::new("daily-progress")
                                .ghost()
                                .small()
                                .px_1p5()
                                .accessibility_label("Progreso de escritura")
                                .tooltip(format!(
                                    "{characters_text} · {}",
                                    self.tip(super::Progress)
                                ))
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .text_size(rems(0.84))
                                        .text_color(cx.theme().muted_foreground)
                                        .child(words_text)
                                        .when(reading > 0 && room > 20., |v| {
                                            v.child("·").child(format!("{} min", number(reading)))
                                        }),
                                )
                                .on_click(cx.listener(|s, _, w, cx| s.progress(w, cx))),
                        )
                        .into_any_element()
                },
            )
            .when(room > 15., |v| {
                v.when_some(self.progress_link(cx), |v, clock| v.child(clock))
            })
            .when(!matches!(b.state(), SaveState::Error(_)), |v| {
                v.child(self.save_status(room >= 31., cx))
            })
            .into_any_element()
    }

    fn entering(&self, element: Div) -> AnyElement {
        if self.prefs.reduced_motion || self.plan.transition == 0 {
            return element.into_any_element();
        }
        element
            .with_animation(
                ("enter", self.plan.transition),
                Animation::new(Duration::from_millis(145)).with_easing(ease_out_quint()),
                |el, t| el.opacity(0.68 + 0.32 * t),
            )
            .into_any_element()
    }
    pub(super) fn content(&self, w: &Window, panels: Panels, cx: &Context<Self>) -> AnyElement {
        let width = panels.center;
        let short = content_size(w).height / w.rem_size() < 22.;
        let writing = self.plan.mode == Mode::Write || self.focus_mode;
        let tight_split = short && width < 50. && self.split.is_some();
        let surface = if self.in_trash(cx) {
            self.trash_surface(width, short, cx)
        } else if writing {
            v_flex()
                .size_full()
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .child(self.manuscripts(width, tight_split, cx)),
                )
                .when(!self.focus_mode && !(short && self.split.is_some()), |v| {
                    v.child(self.footer(panels, title_width(w) <= 72., cx))
                })
                .into_any_element()
        } else {
            if let Some(atlas) = &self.atlas {
                atlas.clone().into_any_element()
            } else {
                self.planner(width, cx)
            }
        };
        h_flex()
            .items_stretch()
            .flex_1()
            .min_h_0()
            .relative()
            .when(panels.bar_width > 0., |r| {
                r.child(self.view_bar(panels.bar_width, cx))
            })
            .when(panels.left && panels.drawer.is_none(), |r| {
                r.child(self.dock(Side::Left, w, cx))
            })
            .child(
                self.entering(
                    div()
                        .relative()
                        .h_full()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .child(surface),
                ),
            )
            .when(panels.right && panels.drawer.is_none(), |r| {
                r.child(self.dock(Side::Right, w, cx))
            })
            .when_some(panels.drawer, |r, side| r.child(self.drawer(side, w, cx)))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::Header;

    #[test]
    fn elementary_close_is_centered_over_the_rail_in_place_of_home() {
        let rail = 4.25;
        let close = 34. / 16.;
        let header = Header::layout(rail, Some(17.), close, false);
        assert!(!header.home_in_rail);
        assert_eq!(header.inset + close / 2., rail / 2.);
        assert_eq!(header.rail_space, header.inset);
        assert_eq!(header.index_space, Some(17.));
    }

    #[test]
    fn project_header_ends_at_the_docked_index_across_button_layouts() {
        for rail in [0., 4.25] {
            for scale in [0.9, 1., 1.25, 2.] {
                for count in 0..=3 {
                    let controls = count as f32 * 34. / (16. * scale);
                    for fullscreen in [false, true] {
                        let h = Header::layout(rail, Some(13.), controls, fullscreen);
                        let start = h.inset + controls + if fullscreen { 0.75 } else { 0. };
                        let width = h.index_space.unwrap();
                        assert!(width > 0. && h.rail_space >= 0.);
                        assert!((start + h.rail_space + width - (rail + 13.)).abs() < 0.0001);
                        assert_eq!(h.home_in_rail, rail > 0. && count == 0);
                    }
                }
            }
        }
    }

    #[test]
    fn the_compact_format_menu_bundles_its_icons() {
        // icon() checks the application's actual asset source in unit tests.
        let _ = super::icon("type");
        for (_, symbol, _, _) in super::FORMATS {
            let _ = super::icon(symbol);
        }
    }
}
