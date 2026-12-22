//! A separate, transient window. Studio remains the single owner of the
//! preferences, the editor selection and all project-specific operations.
use super::Studio;
use crate::{theme, widgets::*};
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, Bounds, Div, FocusHandle, FontWeight, KeyDownEvent, Role,
    TestSupportExt as _, WeakEntity, Window, WindowBounds, WindowDecorations, WindowKind,
    WindowOptions,
    component::{
        ActiveTheme, Disableable, Selectable, Sizable, TitleBar,
        button::{Button, ButtonVariants},
        h_flex,
        menu::{DropdownMenu, PopupMenuItem},
        scroll::ScrollableElement as _,
        switch::Switch,
        v_flex,
    },
    div,
    prelude::*,
    px, rems, size,
};
use lunita_application::{Preferences, Typeface};

pub(super) const FACES: [Typeface; 3] = [Typeface::Serif, Typeface::Sans, Typeface::Mono];
pub(super) const SPACING: [f32; 6] = [1.25, 1.4, 1.5, 1.65, 1.8, 2.];
pub(super) const SIZES: [u8; 16] = [
    12, 14, 16, 17, 18, 19, 20, 21, 22, 23, 24, 26, 28, 32, 36, 38,
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Appearance,
    Writing,
    Spelling,
    Backups,
    Keys,
}

impl Section {
    const ALL: [Self; 5] = [
        Self::Appearance,
        Self::Writing,
        Self::Spelling,
        Self::Backups,
        Self::Keys,
    ];

    fn details(self) -> (&'static str, &'static str) {
        match self {
            Self::Appearance => ("Apariencia", "moon-star"),
            Self::Writing => ("Escritura", "feather"),
            Self::Spelling => ("Ortografía", "spell-check"),
            Self::Backups => ("Copias de seguridad", "database-backup"),
            Self::Keys => ("Atajos", "keyboard"),
        }
    }
}

struct Settings {
    owner: WeakEntity<Studio>,
    parent: AnyWindowHandle,
    section: Section,
    focus: FocusHandle,
}

impl Studio {
    pub(super) fn open_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.settings_open || self.closing || self.files.active {
            return;
        }
        self.settings_open = true;
        // A change to the view bar can remove the button that opened us.
        self.focus_content(w, cx);
        let parent = w.window_handle();
        let owner = cx.weak_entity();
        let options = WindowOptions {
            kind: WindowKind::Dialog,
            app_id: Some("me.lunita.Studio".into()),
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                w.display(cx).map(|display| display.id()),
                size(px(868.), px(574.)),
                cx,
            ))),
            window_min_size: Some(size(px(620.), px(440.))),
            window_decorations: Some(WindowDecorations::Client),
            ..TitleBar::window_options()
        };
        let window = gpui_kit::open_window(options, cx, move |w, cx| {
            w.set_window_title("Ajustes · Lunita Studio");
            cx.new(|cx: &mut Context<Settings>| {
                let focus = cx.focus_handle();
                focus.focus(w, cx);
                if let Some(studio) = owner.upgrade() {
                    cx.observe(&studio, |_, _, cx| cx.notify()).detach();
                    cx.observe_release_in(&studio, w, |_, _, w, _| w.remove_window())
                        .detach();
                } else {
                    w.remove_window();
                }
                cx.on_release(|this, cx| {
                    _ = this.owner.update(cx, |s, _| s.settings_open = false);
                })
                .detach();
                Settings {
                    owner,
                    parent,
                    section: Section::Appearance,
                    focus,
                }
            })
        });
        cx.spawn(async move |this, cx| {
            if let Err(error) = window.await {
                eprintln!("Error al abrir los ajustes. {error}");
                _ = this.update(cx, |s, cx| {
                    s.settings_open = false;
                    s.notice = Some("No se pudo abrir la ventana de ajustes.".into());
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

fn field(title: &'static str, hint: &str, control: impl IntoElement, cx: &App) -> Div {
    h_flex()
        .w_full()
        .flex_none()
        .flex_wrap()
        .gap_4()
        .py(rems(if hint.is_empty() { 0.68 } else { 1. }))
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            v_flex()
                .flex_1()
                .min_w(rems(8.))
                .gap_1()
                .child(div().font_weight(FontWeight::MEDIUM).child(title))
                .when(!hint.is_empty(), |v| {
                    v.child(
                        div()
                            .text_size(rems(0.86))
                            .line_height(rems(1.23))
                            .text_color(cx.theme().muted_foreground)
                            .child(hint.to_owned()),
                    )
                }),
        )
        .child(div().flex_none().child(control))
}

impl Settings {
    fn toggle(
        &self,
        id: &'static str,
        title: &'static str,
        hint: &str,
        checked: bool,
        change: fn(&mut Studio, bool, &mut Window, &mut Context<Studio>),
        cx: &App,
    ) -> Div {
        let owner = self.owner.clone();
        let parent = self.parent;
        let control = Switch::new(id)
            .large()
            .checked(checked)
            .accessibility_label(title)
            .on_change(move |value, _, cx| {
                // Timers for automatic backups must live on the manuscript window.
                _ = parent.update(cx, |_, w, cx| {
                    _ = owner.update(cx, |s, cx| change(s, *value, w, cx));
                });
            });
        field(title, hint, control, cx)
    }

    fn choice<T: Copy + PartialEq + 'static>(
        &self,
        id: &'static str,
        title: &'static str,
        value: T,
        options: &'static [T],
        label: fn(T) -> String,
        set: fn(&mut Preferences, T),
    ) -> impl IntoElement + use<T> {
        let owner = self.owner.clone();
        let focus = self.focus.clone();
        Button::new(id)
            .outline()
            .label(label(value))
            .accessibility_label(format!("{title} · {}", label(value)))
            .child(icon("chevron-down").size_3p5())
            .dropdown_menu(move |mut menu, w, _| {
                for &option in options {
                    let owner = owner.clone();
                    let focus = focus.clone();
                    menu = menu.item(
                        PopupMenuItem::new(label(option))
                            .checked(option == value)
                            .on_click(move |_, w, cx| {
                                let focus = focus.clone();
                                w.on_next_frame(move |w, cx| focus.focus(w, cx));
                                _ = owner.update(cx, |s, cx| s.preference(cx, |p| set(p, option)));
                            }),
                    );
                }
                fit_menu(menu, w)
            })
    }

    fn action(
        &self,
        id: &'static str,
        label: &'static str,
        run: fn(&mut Studio, &mut Window, &mut Context<Studio>),
    ) -> Button {
        let owner = self.owner.clone();
        let parent = self.parent;
        Button::new(id)
            .outline()
            .label(label)
            .child(icon("arrow-up-right").size_4())
            .on_click(move |_, w, cx| {
                // Review, backup and shortcut tools belong to the main window.
                w.remove_window();
                let owner = owner.clone();
                cx.defer(move |cx| {
                    _ = parent.update(cx, |_, w, cx| {
                        w.activate_window();
                        _ = owner.update(cx, |s, cx| run(s, w, cx));
                    });
                });
            })
    }

    fn page(&self, s: &Studio, cx: &App) -> Div {
        let p = &s.prefs;
        let t = cx.theme();
        let page = v_flex().w_full().flex_none();
        match self.section {
            Section::Appearance => page
                .child(self.toggle("pref-dark", "Tema oscuro", "Usa un fondo oscuro en toda la aplicación.", p.dark,
                    |s, on, _, cx| s.preference(cx, |p| p.dark = on), cx))
                .child(self.toggle("pref-bar", "Barra de vistas", "Muestra los accesos a Escribir, Fichas, Esquema y Atlas.", p.view_bar,
                    |s, on, _, cx| s.preference(cx, |p| p.view_bar = on), cx))
                .child(self.toggle("pref-motion", "Reducir movimiento", "Evita las animaciones al cambiar de vista.", p.reduced_motion,
                    |s, on, _, cx| s.preference(cx, |p| p.reduced_motion = on), cx))
                .child(field("Tamaño de la interfaz", "Ajusta los menús, botones y paneles.",
                    self.choice("pref-scale", "Tamaño de la interfaz", (p.scale * 100.).round() as u16,
                        &[90, 100, 110, 125, 150, 175, 200], |v| format!("{v} %"), |p, v| p.scale = v as f32 / 100.), cx)),
            Section::Writing => page
                .child(div().mt_3().p_4().rounded_lg().bg(t.sidebar)
                    .font_family(theme::family(p.typeface)).text_size(rems(p.font_size as f32 / 16.))
                    .line_height(rems(p.font_size as f32 * p.line_spacing / 16.))
                    .child("Amaneció en la isla.\nEl faro seguía encendido."))
                .child(field("Tipografía", "", self.choice("pref-font", "Tipografía", p.typeface, &FACES,
                    |face| theme::family(face).to_owned(), |p, face| p.typeface = face), cx))
                .child(field("Tamaño de letra", "", self.choice("pref-size", "Tamaño de letra", p.font_size, &SIZES,
                    |v| v.to_string(), |p, v| p.font_size = v), cx))
                .child(field("Interlineado", "", self.choice("pref-spacing", "Interlineado", p.line_spacing, &SPACING,
                    |v| format!("{v:.2}").replace('.', ","), |p, v| p.line_spacing = v), cx))
                .child(self.toggle("pref-typewriter", "Máquina de escribir", "Mantén la línea que escribes cerca del centro de la página.", p.typewriter,
                    |s, on, _, cx| s.preference(cx, |p| p.typewriter = on), cx)),
            Section::Spelling => {
                let disabled = s.in_trash(cx) || s.editor.read(cx).read_only(cx);
                page.child(self.toggle("pref-spelling", "Subrayar al escribir", "Marca las palabras que el diccionario de español no reconoce.", p.spelling,
                    |s, on, _, cx| s.preference(cx, |p| p.spelling = on), cx))
                    .child(self.toggle("pref-auto", "Autocorregir al escribir", "Corrige errores frecuentes al terminar una palabra. Usa Ctrl+Z para deshacer.", p.autocorrect,
                        |s, on, _, cx| s.preference(cx, |p| p.autocorrect = on), cx))
                    .child(h_flex().flex_wrap().mt_5().gap_3()
                        .child(self.action("pref-review", "Revisar ortografía", |s, w, cx| s.review_step(true, w, cx)).disabled(disabled))
                        .child(self.action("pref-dictionary", "Diccionario", Studio::show_dictionary).disabled(disabled)))
                    .when(disabled, |v| v.child(div().mt_3().text_sm().text_color(t.muted_foreground)
                        .child("Abre un texto editable para revisar su ortografía.")))
            }
            Section::Backups => page
                .child(self.toggle("pref-backups", "Copias automáticas", "Crea una copia al cerrar y cada 15 minutos si hay cambios.", p.backups, Studio::set_backups, cx))
                .child(div().mt_5().text_color(t.muted_foreground)
                    .child("Si desactivas esta opción, Lunita seguirá guardando tu historia mientras escribes y conservará las copias que ya tienes."))
                .child(h_flex().mt_5().child(self.action("pref-archive", "Ver copias de seguridad", |s, w, cx| s.show_backups(w, cx)))),
            Section::Keys => page
                .child(field("Atajos de teclado", "Consulta o cambia las teclas para cada acción.",
                    self.action("pref-keys", "Personalizar", |s, w, cx| s.shortcuts(w, cx)), cx))
                .child(field("Acceso rápido", "Busca una acción por su nombre.",
                    self.action("pref-commands", "Buscar", |s, w, cx| s.palette(false, w, cx)), cx)),
        }
    }

    fn navigation(&self, compact: bool, cx: &Context<Self>) -> AnyElement {
        let t = cx.theme();
        if compact {
            let selected = self.section;
            let owner = cx.weak_entity();
            let (title, symbol) = selected.details();
            return Button::new("settings-sections")
                .ghost()
                .icon(icon(symbol))
                .label(if selected == Section::Backups {
                    "Copias"
                } else {
                    title
                })
                .child(icon("chevron-down"))
                .accessibility_label(format!("Sección · {title}"))
                .dropdown_menu(move |mut menu, w, _| {
                    for section in Section::ALL {
                        let owner = owner.clone();
                        let (name, symbol) = section.details();
                        menu = menu.item(
                            PopupMenuItem::new(name)
                                .icon(icon(symbol))
                                .checked(section == selected)
                                .on_click(move |_, w, cx| {
                                    _ = owner.update(cx, |s, cx| {
                                        let focus = s.focus.clone();
                                        w.on_next_frame(move |w, cx| focus.focus(w, cx));
                                        s.section = section;
                                        cx.notify();
                                    });
                                }),
                        );
                    }
                    fit_menu(menu, w)
                })
                .into_any_element();
        }
        let mut nav = v_flex()
            .w(rems(14.5))
            .h_full()
            .flex_none()
            .bg(t.sidebar)
            .border_r_1()
            .border_color(t.border)
            .px_3()
            .pt_6()
            .gap_1();
        for section in Section::ALL {
            let (title, symbol) = section.details();
            let active = section == self.section;
            nav = nav.child(
                Button::new(("settings-section", section as usize))
                    .ghost()
                    .w_full()
                    .h(rems(2.8))
                    .justify_start()
                    .accessibility_label(title)
                    .selected(active)
                    .child(
                        h_flex()
                            .w_full()
                            .gap_3()
                            .text_color(if active {
                                t.sidebar_accent_foreground
                            } else {
                                t.sidebar_foreground
                            })
                            .child(icon(symbol).size(rems(1.16)))
                            .child(div().text_size(rems(0.93)).child(title)),
                    )
                    .when(active, |b| b.bg(t.sidebar_accent))
                    .on_click(cx.listener(move |s, _, w, cx| {
                        // A switch in the previous section may still hold focus.
                        s.focus.focus(w, cx);
                        s.section = section;
                        cx.notify();
                    })),
            );
        }
        nav.into_any_element()
    }
}

impl Render for Settings {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div().into_any_element();
        };
        let s = owner.read(cx);
        let t = cx.theme();
        let width = content_size(w).width / w.rem_size();
        let short = content_size(w).height / w.rem_size() < 22.;
        let compact = width < 43. || short;
        let title = TitleBar::new()
            .bg(t.background)
            .border_color(t.border)
            .h(rems(if short { 2.3 } else { 3.1 }))
            .child(
                h_flex()
                    .gap_2()
                    .pl_2()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(icon("settings").size_5().text_color(t.primary))
                    .child("Ajustes"),
            );
        let mut main = h_flex().w_full().flex_1().min_h_0().items_stretch();
        if !compact {
            main = main.child(self.navigation(false, cx));
        }
        let mut content = v_flex()
            .h_full()
            .flex_1()
            .min_w_0()
            .max_w(rems(46.))
            .mx_auto()
            .px(rems(if compact { 1. } else { 2. }));
        let done = || {
            Button::new("settings-done")
                .primary()
                .label("Listo")
                .px(rems(if short { 0.75 } else { 1.5 }))
                .on_click(|_, w, _| w.remove_window())
        };
        if compact {
            content = content.child(
                h_flex()
                    .flex_none()
                    .py_2()
                    .border_b_1()
                    .border_color(t.border)
                    .justify_between()
                    .child(self.navigation(true, cx))
                    .when(short, |v| v.child(done())),
            );
        }
        let page = v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .when(!compact, |v| {
                v.child(
                    div()
                        .mt_6()
                        .mb_1()
                        .text_size(rems(1.4))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.section.details().0),
                )
            })
            .child(self.page(s, cx))
            .pb_3()
            .overflow_y_scrollbar()
            .id(("settings-page", self.section as usize));
        let footer = h_flex()
            .flex_none()
            .w_full()
            .justify_between()
            .gap_3()
            .py(rems(0.95))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(rems(0.82))
                    .text_color(t.muted_foreground)
                    .child(if width < 25. {
                        "Guardado automático"
                    } else {
                        "Los cambios se guardan automáticamente."
                    }),
            )
            .child(done());
        v_flex()
            .size_full()
            .id("settings-window")
            .role(Role::Dialog)
            .aria_label("Ajustes")
            .test_support()
            .font_family(theme::UI)
            .text_color(t.foreground)
            .bg(t.background)
            .track_focus(&self.focus)
            .on_key_down(|ev: &KeyDownEvent, w, cx| {
                let key = &ev.keystroke;
                if key.key == "escape" || (key.modifiers.control && key.key == "w") {
                    cx.stop_propagation();
                    w.remove_window();
                }
            })
            .child(title)
            .child(main.child(content.child(page).when(!short, |v| v.child(footer))))
            .into_any_element()
    }
}
