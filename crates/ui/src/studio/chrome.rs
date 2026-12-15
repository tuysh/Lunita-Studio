//! Keep editing tools close to the page and project controls above all views.
use super::{Studio, forms::Field, plan::Mode};
use crate::{editor::Command, theme, widgets::*};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, Div, Focusable, FontWeight, Window,
    component::{
        ActiveTheme, Disableable, Selectable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
        h_flex,
        menu::{DropdownMenu, PopupMenuItem},
        v_flex,
    },
    div, ease_out_quint, img,
    prelude::*,
    rems,
};
use lunita_application::{Preferences, SaveState, Typeface};
use lunita_domain::Mark;
use std::time::Duration;

#[derive(Default, Clone, Copy, PartialEq)]
pub(super) enum Side {
    #[default]
    Left,
    Right,
}
#[derive(Default, Clone, Copy)]
pub(super) struct Panels {
    pub(super) left: bool,
    pub(super) right: bool,
    pub(super) center: f32,
}
impl Studio {
    pub(super) fn panels(&self, w: &Window) -> Panels {
        let available = w.viewport_size().width / w.rem_size();
        let p = &self.prefs;
        let mut left = p.binder && !self.focus_mode;
        let mut right = p.inspector && !self.focus_mode;
        if available < 34. + p.left_width + p.right_width && left && right {
            left = self.priority == Side::Left;
            right = !left;
        }
        if !self.force_panel {
            left &= available >= p.left_width + 30.;
            right &= available >= p.right_width + 30.;
        }
        let center = available
            - if left { p.left_width } else { 0. }
            - if right { p.right_width } else { 0. };
        Panels {
            left,
            right,
            center,
        }
    }
    pub(super) fn toggle_panel(&mut self, side: Side, w: &mut Window, cx: &mut Context<Self>) {
        let panels = self.panels(w);
        self.priority = side;
        self.focus_mode = false;
        self.force_panel = match side {
            Side::Left => {
                self.prefs.binder = !panels.left;
                !panels.left
            }
            Side::Right => {
                self.prefs.inspector = !panels.right;
                !panels.right
            }
        };
        self.plan.transition += 1;
        self.save_preferences(cx);
        self.focus_content(w, cx);
        cx.notify();
    }
    pub(super) fn focus_content(&self, w: &mut Window, cx: &mut Context<Self>) {
        if self.plan.mode == Mode::Write || self.focus_mode {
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
        self.save_preferences(cx);
        cx.notify();
    }
    pub(super) fn adjust_size(&mut self, delta: i8, cx: &mut Context<Self>) {
        self.preference(cx, |p| {
            p.font_size = p.font_size.saturating_add_signed(delta).clamp(12, 38)
        });
    }

    fn mode_switch(&self, labels: bool, cx: &Context<Self>) -> impl IntoElement {
        let t = cx.theme();
        let mut tabs = h_flex()
            .flex_none()
            .rounded_lg()
            .p(rems(0.2))
            .gap_0p5()
            .bg(t.muted);
        for (i, (mode, symbol, label)) in Mode::ALL.into_iter().enumerate() {
            let selected = mode == self.plan.mode;
            let style = ButtonCustomVariant::new(cx)
                .color(if selected { t.primary } else { t.transparent })
                .foreground(if selected {
                    t.primary_foreground
                } else {
                    t.muted_foreground
                })
                .hover(if selected {
                    t.primary_hover
                } else {
                    t.list_hover
                })
                .hover_foreground(if selected {
                    t.primary_foreground
                } else {
                    t.primary
                })
                .active(if selected {
                    t.primary_active
                } else {
                    t.sidebar_accent
                })
                .shadow(false);
            let control = Button::new(("mode", i))
                .custom(style)
                .icon(icon(symbol))
                .accessibility_label(label)
                .when(labels, |b| b.label(label))
                .tooltip(format!("{label} · Ctrl+{}", i + 1))
                .on_click(cx.listener(move |s, _, w, cx| s.mode(mode, w, cx)));
            tabs = tabs.child(control);
        }
        tabs
    }
    fn quick_prefs(&self, cx: &Context<Self>) -> AnyElement {
        let owner = cx.weak_entity();
        let p = &self.prefs;
        let (dark, steady, typewriter, scale) = (p.dark, p.reduced_motion, p.typewriter, p.scale);
        tool("settings", "settings-2", "Preferencias")
            .dropdown_menu(move |mut m, _, _| {
                let toggle = |label, checked, f: fn(&mut Preferences)| {
                    let owner = owner.clone();
                    PopupMenuItem::new(label)
                        .checked(checked)
                        .on_click(move |_, _, cx| {
                            _ = owner.update(cx, |s, cx| s.preference(cx, f));
                        })
                };
                m = m
                    .label("Escritura")
                    .item(toggle("Tema oscuro", dark, |p| p.dark = !p.dark))
                    .item(toggle("Máquina de escribir", typewriter, |p| {
                        p.typewriter = !p.typewriter
                    }))
                    .item(toggle("Reducir movimiento", steady, |p| {
                        p.reduced_motion = !p.reduced_motion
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

    fn project_menu(&self, space: f32, cx: &Context<Self>) -> AnyElement {
        let owner = cx.weak_entity();
        let title = self.book.read(cx).project().title().to_owned();
        Button::new("project-menu")
            .ghost()
            .accessibility_label("Menú del proyecto")
            .child(
                h_flex()
                    .gap_2()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .when(space > 46., |v| {
                        v.child(
                            div()
                                .max_w(rems((space * 0.2).min(18.)))
                                .truncate()
                                .child(title),
                        )
                    })
                    .child(icon(if space > 46. { "chevron-down" } else { "menu" }).size_3p5()),
            )
            .dropdown_menu(move |m, _, _| {
                let field = |name, symbol, action| {
                    let owner = owner.clone();
                    PopupMenuItem::new(name)
                        .icon(icon(symbol))
                        .on_click(move |_, w, cx| {
                            _ = owner.update(cx, |s, cx| s.prompt(action, w, cx));
                        })
                };
                m.item(field("Nombre del proyecto", "pencil", Field::ProjectName))
                    .item(field("Meta del manuscrito", "target", Field::BookGoal))
            })
            .into_any_element()
    }
    pub(super) fn top(&self, w: &Window, panels: Panels, cx: &Context<Self>) -> AnyElement {
        let space = w.viewport_size().width / w.rem_size();
        let t = cx.theme();
        let compact = space < 64.;
        h_flex()
            .w_full()
            .h(rems(3.65))
            .px(rems(if compact { 0.55 } else { 1.1 }))
            .flex_none()
            .border_b_1()
            .border_color(t.border)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .when(space > 34., |v| v.child(img("lunita.svg").size(rems(1.97))))
                    .when(space > 64., |v| {
                        v.child(
                            div()
                                .mr_1()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(rems(1.07))
                                .child("Lunita"),
                        )
                        .child(rule(cx))
                    })
                    .child(self.project_menu(space, cx)),
            )
            .child(self.mode_switch(!compact, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .justify_end()
                    .when(space > 72., |v| {
                        v.child(self.save_status(cx)).child(rule(cx))
                    })
                    .when(space > 43., |v| {
                        v.child(
                            tool(
                                "dark",
                                if self.prefs.dark { "sun" } else { "moon" },
                                "Cambiar tema · Ctrl+Mayús+L",
                            )
                            .on_click(cx.listener(|s, _, _, cx| s.toggle_theme(cx))),
                        )
                    })
                    .when(space > 36., |v| {
                        v.child(
                            tool("focus", "focus", "Concentración · F11")
                                .on_click(cx.listener(|s, _, w, cx| s.composition(w, cx))),
                        )
                    })
                    .when(space > 43., |v| v.child(rule(cx)))
                    .child(
                        tool("binder", "panel-left", "Proyecto · Ctrl+Mayús+B")
                            .selected(panels.left)
                            .on_click(cx.listener(|s, _, w, cx| s.toggle_panel(Side::Left, w, cx))),
                    )
                    .child(
                        tool("inspector", "panel-right", "Inspector · Ctrl+Mayús+I")
                            .selected(panels.right)
                            .on_click(
                                cx.listener(|s, _, w, cx| s.toggle_panel(Side::Right, w, cx)),
                            ),
                    )
                    .child(self.quick_prefs(cx)),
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
            .dropdown_menu(move |mut menu, _, _| {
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
                menu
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
            .dropdown_menu(move |mut menu, _, _| {
                for value in [12, 14, 16, 17, 18, 19, 20, 21, 22, 24, 26, 28, 32, 36, 38] {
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
                menu
            })
            .into_any_element()
    }
    fn spacing(&self, cx: &Context<Self>) -> AnyElement {
        let owner = cx.weak_entity();
        let spacing = self.prefs.line_spacing;
        tool("spacing", "list-chevrons-up-down", "Interlineado")
            .dropdown_menu(move |mut menu, _, _| {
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
                menu
            })
            .into_any_element()
    }
    fn toolbar(&self, width: f32, cx: &Context<Self>) -> AnyElement {
        h_flex()
            .w_full()
            .flex_none()
            .h_12()
            .px_3()
            .gap_0p5()
            .border_b_1()
            .border_color(cx.theme().border)
            .when(width > 44., |v| {
                v.child(
                    tool("back", "chevron-left", "Anterior · Ctrl+Re Pág")
                        .on_click(cx.listener(|s, _, w, cx| s.adjacent(false, w, cx))),
                )
                .child(
                    tool("next", "chevron-right", "Siguiente · Ctrl+Av Pág")
                        .on_click(cx.listener(|s, _, w, cx| s.adjacent(true, w, cx))),
                )
            })
            .child(div().flex_1())
            .when(width > 24., |v| {
                v.child(self.edit_tool(Command::Undo, "undo-2", "Deshacer · Ctrl+Z", cx))
                    .child(self.edit_tool(Command::Redo, "redo-2", "Rehacer · Ctrl+Mayús+Z", cx))
                    .child(rule(cx))
            })
            .when(width > 34., |v| v.child(self.typefaces(cx)))
            .when(width > 24., |v| {
                v.child(self.font_sizes(cx)).child(rule(cx))
            })
            .child(self.edit_tool(Command::Toggle(Mark::Bold), "bold", "Negrita · Ctrl+B", cx))
            .child(self.edit_tool(
                Command::Toggle(Mark::Italic),
                "italic",
                "Cursiva · Ctrl+I",
                cx,
            ))
            .child(self.edit_tool(
                Command::Toggle(Mark::Underline),
                "underline",
                "Subrayado · Ctrl+U",
                cx,
            ))
            .when(width > 21., |v| {
                v.child(self.edit_tool(
                    Command::Toggle(Mark::Strike),
                    "strikethrough",
                    "Tachado",
                    cx,
                ))
                .child(self.edit_tool(
                    Command::Toggle(Mark::Highlight),
                    "highlighter",
                    "Resaltar",
                    cx,
                ))
            })
            .when(width > 27., |v| v.child(rule(cx)).child(self.spacing(cx)))
            .child(div().flex_1())
            .when(width > 44., |v| v.child(div().w(rems(4.125))))
            .into_any_element()
    }

    pub(super) fn save_status(&self, cx: &Context<Self>) -> Button {
        let (symbol, label) = match self.book.read(cx).state() {
            SaveState::Saved => ("check-check", "Guardado"),
            SaveState::Modified => ("pencil", "Modificado"),
            SaveState::Saving => ("save", "Guardando…"),
            SaveState::Error(_) => ("alert-circle", "Reintentar"),
        };
        Button::new("save")
            .ghost()
            .accessibility_label(label)
            .child(
                h_flex()
                    .gap_1p5()
                    .text_size(tiny())
                    .text_color(cx.theme().muted_foreground)
                    .child(icon(symbol))
                    .child(label),
            )
            .tooltip(format!("Guardar · Ctrl+S\n{}", self.path.display()))
            .on_click(cx.listener(|s, _, w, cx| s.save(w, cx)))
    }
    fn footer(&self, width: f32, small: bool, cx: &Context<Self>) -> AnyElement {
        let b = self.book.read(cx);
        let node = b.project().node(b.selected()).unwrap();
        let words = node.words;
        let size = self.prefs.font_size;
        let chars = node.characters;
        let reading = words.div_ceil(220);
        h_flex()
            .w_full()
            .h_10()
            .flex_none()
            .px_4()
            .gap_2()
            .text_size(tiny())
            .border_t_1()
            .border_color(cx.theme().border)
            .text_color(cx.theme().muted_foreground)
            .child(format!("{} palabras", number(words)))
            .when(width > 26., |v| {
                v.child("·").child(format!("{} caracteres", number(chars)))
            })
            .when(width > 40., |v| {
                v.child(rule(cx))
                    .child(icon("clock").size_3p5())
                    .child(format!("{reading} min"))
            })
            .child(div().flex_1())
            .when(small && width > 21., |v| v.child(self.save_status(cx)))
            .when(width > 30., |v| {
                v.child(
                    tool("smaller", "minus", "Reducir letra · Ctrl+−")
                        .disabled(size == 12)
                        .on_click(cx.listener(|s, _, _, cx| s.adjust_size(-1, cx))),
                )
                .child(
                    Button::new("reset-zoom")
                        .ghost()
                        .tooltip("Tamaño original · Ctrl+0")
                        .child(
                            div()
                                .text_size(tiny())
                                .child(format!("{:.0} %", size as f32 * 100. / 19.)),
                        )
                        .on_click(
                            cx.listener(|s, _, _, cx| s.preference(cx, |p| p.font_size = 19)),
                        ),
                )
                .child(
                    tool("larger", "plus", "Aumentar letra · Ctrl++")
                        .disabled(size == 38)
                        .on_click(cx.listener(|s, _, _, cx| s.adjust_size(1, cx))),
                )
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
        let writing = self.plan.mode == Mode::Write || self.focus_mode;
        let surface = if writing {
            v_flex()
                .size_full()
                .when(!self.focus_mode, |v| v.child(self.toolbar(width, cx)))
                .child(div().flex_1().min_h_0().child(self.editor.clone()))
                .when(!self.focus_mode, |v| {
                    v.child(self.footer(width, w.viewport_size().width / w.rem_size() <= 72., cx))
                })
                .when(self.focus_mode, |v| {
                    v.child(
                        div().absolute().right_4().top_4().child(
                            tool("escape", "minimize", "Salir de concentración · Esc")
                                .on_click(cx.listener(|s, _, w, cx| s.composition(w, cx))),
                        ),
                    )
                })
                .into_any_element()
        } else {
            self.planner(width, cx)
        };
        h_flex()
            .items_stretch()
            .flex_1()
            .min_h_0()
            .when(panels.left, |r| r.child(self.tree(w, cx)))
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
            .when(panels.right, |r| r.child(self.panel(cx)))
            .into_any_element()
    }
}
