//! Keep editing tools close to the page and project controls above all views.
use super::{
    Studio,
    panels::{Panels, Side},
    plan::Mode,
    selection::character_label,
};
use crate::{editor::Command, theme, widgets::*};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, Div, Focusable, FontWeight, Role,
    TestSupportExt as _, Window,
    component::{
        ActiveTheme, Disableable, Selectable, Sizable,
        button::{Button, ButtonVariants},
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
            let control = Button::new(("mode", i))
                .when(selected, |b| b.primary())
                .when(!selected, |b| b.ghost())
                .icon(icon(symbol))
                .accessibility_label(label)
                .when(labels, |b| b.label(label))
                .tooltip(match mode {
                    Mode::Write => self.tip(super::Write),
                    Mode::Cards => self.tip(super::Cards),
                    Mode::Outline => self.tip(super::Outline),
                    Mode::Atlas => self.tip(super::OpenAtlas),
                })
                .on_click(cx.listener(move |s, _, w, cx| s.mode(mode, w, cx)));
            tabs = tabs.child(control);
        }
        tabs
    }
    fn quick_prefs(&self, cx: &Context<Self>) -> AnyElement {
        let owner = cx.weak_entity();
        let p = &self.prefs;
        let (dark, steady, typewriter, scale) = (p.dark, p.reduced_motion, p.typewriter, p.scale);
        let (spelling, automatic) = (p.spelling, p.autocorrect);
        let review_label = self.tip(super::ReviewSpelling);
        let can_review = !self.in_trash(cx) && !self.editor.read(cx).read_only(cx);
        tool("settings", "settings-2", "Preferencias")
            .dropdown_menu(move |mut m, w, _| {
                let toggle = |label, checked, f: fn(&mut Preferences)| {
                    let owner = owner.clone();
                    PopupMenuItem::new(label)
                        .checked(checked)
                        .on_click(move |_, _, cx| {
                            _ = owner.update(cx, |s, cx| s.preference(cx, f));
                        })
                };
                let commands = owner.clone();
                let keys = owner.clone();
                let review = owner.clone();
                m = fit_menu(m, w)
                    .item(
                        PopupMenuItem::new("Paleta de comandos")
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
        let label = match (writing, split, continuous) {
            (true, true, _) => "Dividida",
            (true, _, true) => "Continua",
            _ => "Vista",
        };
        Button::new("view")
            .ghost()
            .accessibility_label("Vista y paneles")
            .tooltip("Vista y paneles")
            .when(space > 38., |b| {
                b.label(label).child(icon("chevron-down").size_3p5())
            })
            .when(space <= 38., |b| b.icon(icon("panels-top-left")))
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
                m = fit_menu(m, w)
                    .check_side(gpui_kit::component::Side::Right)
                    .item(
                        PopupMenuItem::new("Ir a un documento")
                            .icon(icon("file-text"))
                            .action(Box::new(super::GoToDocument)),
                    )
                    .separator()
                    .label("Editor")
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
                    )
                    .item(
                        PopupMenuItem::new("Comentarios")
                            .icon(icon("message-square-text"))
                            .action(Box::new(super::ShowComments)),
                    );
                if space <= 32. {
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

    pub(super) fn top(&self, w: &Window, panels: Panels, cx: &Context<Self>) -> AnyElement {
        let space = title_width(w);
        let trash = self.in_trash(cx);
        let t = cx.theme();
        let atlas = self.plan.mode == Mode::Atlas;
        let compact = space < 70.;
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
        let content = h_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .px(rems(if compact { 0.5 } else { 0.95 }))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .when(space > 35., |v| {
                        v.child(
                            Button::new("return-home")
                                .ghost()
                                .p_0()
                                .size(rems(1.97))
                                .accessibility_label("Volver a Inicio")
                                .tooltip(self.tip(super::ReturnHome))
                                .child(img("lunita.svg").size(rems(1.97)))
                                .on_click(cx.listener(|s, _, w, cx| s.home(w, cx))),
                        )
                    })
                    .when(space > 64., |v| {
                        v.child(
                            div()
                                .mx_1()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(rems(1.07))
                                .child("Lunita"),
                        )
                        .child(rule(cx))
                    })
                    .when((space > 25. || trash) && !atlas, |v| {
                        v.child(
                            tool("binder", "panel-left", self.tip(super::ToggleBinder))
                                .selected(panels.left)
                                .on_click(
                                    cx.listener(|s, _, w, cx| s.toggle_panel(Side::Left, w, cx)),
                                ),
                        )
                    })
                    .child(self.project_menu(space, cx)),
            )
            .when(!trash, |bar| bar.child(self.mode_switch(!compact, cx)))
            .when(trash, |bar| bar.child(self.trash_return(space, cx)))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .justify_end()
                    .when(
                        space > 72. && !matches!(self.book.read(cx).state(), SaveState::Error(_)),
                        |v| v.child(self.save_status(cx)).child(rule(cx)),
                    )
                    .when(space > 32., |v| {
                        v.child(
                            tool("search", "search", self.tip(super::QuickSearch)).on_click(
                                cx.listener(|s, _, w, cx| s.find(super::Scope::Project, w, cx)),
                            ),
                        )
                    })
                    .when(!trash, |r| r.child(self.view_menu(space, panels, cx)))
                    .when(!trash && space > 25. && !atlas, |v| {
                        v.child(
                            tool("inspector", "panel-right", self.tip(super::ToggleInspector))
                                .selected(panels.right)
                                .on_click(
                                    cx.listener(|s, _, w, cx| s.toggle_panel(Side::Right, w, cx)),
                                ),
                        )
                    })
                    .child(self.quick_prefs(cx)),
            );
        bar.h(rems(title_height(height)))
            .child(content)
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
    fn toolbar(&self, width: f32, short: bool, cx: &Context<Self>) -> AnyElement {
        h_flex()
            .w_full()
            .flex_none()
            .h(rems(if short { 2.45 } else { 3. }))
            .px_3()
            .gap_0p5()
            .border_b_1()
            .border_color(cx.theme().border)
            .when(width > 44., |v| {
                v.child(
                    tool("back", "chevron-left", self.tip(super::PreviousScene))
                        .on_click(cx.listener(|s, _, w, cx| s.adjacent(false, w, cx))),
                )
                .child(
                    tool("next", "chevron-right", self.tip(super::NextScene))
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
            .children(
                FORMATS
                    .into_iter()
                    .take(if width > 21. { 5 } else { 3 })
                    .map(|(mark, symbol, _, hint)| {
                        self.edit_tool(Command::Toggle(mark), symbol, hint, cx)
                    }),
            )
            .when(width > 27., |v| v.child(rule(cx)).child(self.spacing(cx)))
            .child(div().flex_1())
            .when(width > 30., |v| {
                v.child(
                    tool(
                        "review-spelling",
                        "spell-check",
                        self.tip(super::ReviewSpelling),
                    )
                    .selected(self.review.is_some())
                    .disabled(self.editor.read(cx).read_only(cx))
                    .when(width > 48., |b| b.label("Revisar"))
                    .on_click(cx.listener(|s, _, w, cx| {
                        if s.review.is_some() {
                            s.close_review(w, cx);
                        } else {
                            s.review_step(true, w, cx);
                        }
                    })),
                )
            })
            .into_any_element()
    }

    fn save_status(&self, cx: &Context<Self>) -> Button {
        let (symbol, label) = match self.book.read(cx).state() {
            SaveState::Saved if self.files.active => ("clock", "Procesando…"),
            SaveState::Saved => ("check-check", "Guardado"),
            SaveState::Modified => ("pencil", "Modificado"),
            SaveState::Saving => ("save", "Guardando…"),
            SaveState::Error(_) => ("circle-alert", "Reintentar"),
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
            .tooltip(format!(
                "{}\n{}",
                self.tip(super::Save),
                self.path.display()
            ))
            .on_click(cx.listener(|s, _, w, cx| s.save(w, cx)))
    }
    fn footer(&self, width: f32, small: bool, cx: &Context<Self>) -> AnyElement {
        let b = self.book.read(cx);
        let node = b.project().node(b.selected()).unwrap();
        let words = node.words;
        let size = self.prefs.font_size;
        let chars = node.characters;
        let reading = words.div_ceil(220);
        let pane = self.split.as_ref().map(|p| p.active_left);
        let title_space = if width < 29. {
            0.
        } else {
            (width * 0.19).min(11.)
        };
        let room = if pane.is_some() {
            width - title_space - 3.
        } else {
            width
        };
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
                    let wide = room >= if small { 48. } else { 37. };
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
                        .when(!self.editor.read(cx).read_only(cx) && room >= 26., |v| {
                            v.child(
                                tool(
                                    "comment-selection",
                                    "message-square-plus",
                                    self.tip(super::NewComment),
                                )
                                .small()
                                .flex_none()
                                .when(room >= if small { 54. } else { 46. }, |b| {
                                    b.label("Comentar")
                                })
                                .on_click(cx.listener(|s, _, w, cx| s.comments(true, w, cx))),
                            )
                        })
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
                        .child(div().flex_none().child(words_text))
                        .when(room > if small { 42. } else { 30. }, |v| {
                            v.child("·").child(div().flex_none().child(characters_text))
                        })
                        .when(room > if small { 53. } else { 44. }, |v| {
                            v.child(rule(cx))
                                .child(icon("clock").size_3p5())
                                .child(format!("{} min", number(reading)))
                        })
                        .into_any_element()
                },
            )
            .when(
                small && room > 21. && !matches!(b.state(), SaveState::Error(_)),
                |v| v.child(self.save_status(cx)),
            )
            .when(room > 16., |v| v.child(self.progress_link(room, small, cx)))
            .when(room > 34., |v| {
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
        let short = content_size(w).height / w.rem_size() < 22.;
        let writing = self.plan.mode == Mode::Write || self.focus_mode;
        let tight_split = short && width < 50. && self.split.is_some();
        let surface = if self.in_trash(cx) {
            self.trash_surface(width, short, cx)
        } else if writing {
            v_flex()
                .size_full()
                .when(!self.focus_mode && !tight_split, |v| {
                    v.child(self.toolbar(width, short, cx))
                })
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .child(self.manuscripts(width, tight_split, cx)),
                )
                .when(!self.focus_mode && !(short && self.split.is_some()), |v| {
                    v.child(self.footer(width, title_width(w) <= 72., cx))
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
    #[test]
    fn the_compact_format_menu_bundles_its_icons() {
        // icon() checks the application's actual asset source in unit tests.
        let _ = super::icon("type");
        for (_, symbol, _, _) in super::FORMATS {
            let _ = super::icon(symbol);
        }
    }
}
