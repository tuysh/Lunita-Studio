//! The same table drives the actual bindings, settings dialog and tooltips.
mod palette;
use super::*;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::{
    Action, KeyBindingContextPredicate, Keystroke, OperatingSystem,
    component::{
        WindowExt,
        button::ButtonVariants,
        dialog::{DialogAction, DialogFooter},
        h_flex,
    },
    div, rems,
};
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

type Keys = BTreeMap<String, String>;

#[derive(Clone, Copy)]
struct Entry {
    id: &'static str,
    group: usize,
    title: &'static str,
    default: &'static str,
    action_type: std::any::TypeId,
    action: fn() -> Box<dyn Action>,
}

macro_rules! shortcut {
    ($group:literal, $action:ident, $name:literal, $key:literal) => {
        Entry {
            id: stringify!($action),
            group: $group,
            title: $name,
            default: $key,
            action_type: std::any::TypeId::of::<$action>(),
            action: || Box::new($action),
        }
    };
}
const ENTRIES: &[Entry] = &[
    shortcut!(0, Write, "Escribir", "ctrl-1"),
    shortcut!(0, Cards, "Fichas", "ctrl-2"),
    shortcut!(0, Outline, "Esquema", "ctrl-3"),
    shortcut!(0, OpenAtlas, "Atlas de la historia", "ctrl-4"),
    shortcut!(0, Progress, "Progreso de escritura", "ctrl-5"),
    shortcut!(0, ToggleBinder, "Panel del proyecto", "ctrl-shift-b"),
    shortcut!(0, FocusTree, "Ir al índice del proyecto", "f6"),
    shortcut!(0, ToggleInspector, "Inspector", "f7"),
    shortcut!(0, ShowVersions, "Instantáneas", "f9"),
    shortcut!(0, ShowComments, "Comentarios", "ctrl-shift-m"),
    shortcut!(1, NewComment, "Comentar selección", "ctrl-alt-m"),
    shortcut!(0, ToggleContinuous, "Escritura continua", "f5"),
    shortcut!(0, ToggleSplit, "Dividir editor", "ctrl-shift-d"),
    shortcut!(0, OtherPane, "Cambiar de panel", "f8"),
    shortcut!(0, FocusMode, "Concentración", "f11"),
    shortcut!(0, ToggleTheme, "Cambiar tema", "ctrl-shift-l"),
    shortcut!(1, ReturnHome, "Volver a Inicio", "ctrl-shift-w"),
    shortcut!(1, NewProject, "Nueva historia", "ctrl-shift-n"),
    shortcut!(1, OpenProject, "Abrir historia", "ctrl-o"),
    shortcut!(1, ImportBook, "Importar manuscrito", "ctrl-shift-o"),
    shortcut!(1, Save, "Guardar", "ctrl-s"),
    shortcut!(1, SaveCopy, "Guardar una copia", "ctrl-shift-s"),
    shortcut!(1, ShowBackups, "Copias de seguridad", "ctrl-alt-b"),
    shortcut!(1, Compile, "Exportar manuscrito", "ctrl-shift-e"),
    shortcut!(1, NewScene, "Nueva escena", "ctrl-n"),
    shortcut!(1, NewFolder, "Nueva carpeta", "ctrl-alt-n"),
    shortcut!(1, NextScene, "Escena siguiente", "ctrl-pagedown"),
    shortcut!(1, PreviousScene, "Escena anterior", "ctrl-pageup"),
    shortcut!(1, GoToDocument, "Ir a un documento", "ctrl-p"),
    shortcut!(1, ShowCommands, "Acceso rápido", "ctrl-shift-p"),
    shortcut!(1, QuickSearch, "Buscar en el proyecto", "ctrl-k"),
    shortcut!(1, FindText, "Buscar en esta escena", "ctrl-f"),
    shortcut!(1, ReplaceText, "Buscar y reemplazar", "ctrl-h"),
    shortcut!(1, ReviewSpelling, "Revisar ortografía", "f3"),
    shortcut!(1, PreviousIssue, "Aviso anterior", "shift-f3"),
];

const FIXED: &[(&str, &str)] = &[
    ("Menú de la palabra", "Mayús+F10"),
    ("Deshacer", "Ctrl+Z"),
    ("Rehacer", "Ctrl+Mayús+Z"),
    ("Negrita", "Ctrl+B"),
    ("Cursiva", "Ctrl+I"),
    ("Subrayado", "Ctrl+U"),
    ("Pegar sin formato", "Ctrl+Mayús+V"),
    ("Aumentar o reducir letra", "Ctrl++  /  Ctrl+−"),
    ("Tamaño original", "Ctrl+0"),
    ("Renombrar en el índice", "F2"),
    ("Reordenar o anidar", "Ctrl+Mayús+↑ ↓ ← →"),
    ("Mover a la papelera en el índice", "Supr"),
    ("Salir de concentración", "Esc"),
    ("Ajustes", "Ctrl+,"),
    ("Atajos de teclado", "F1"),
    ("Cerrar ventana", "Ctrl+Q"),
];

fn text(shortcut: &str) -> String {
    let mut label = String::with_capacity(shortcut.len() + 2);
    for (i, key) in shortcut.split('-').enumerate() {
        if i > 0 {
            label.push('+');
        }
        match key {
            "ctrl" => label.push_str("Ctrl"),
            "alt" => label.push_str("Alt"),
            "shift" => label.push_str("Mayús"),
            "pageup" => label.push_str("Re Pág"),
            "pagedown" => label.push_str("Av Pág"),
            _ => label.extend(key.chars().flat_map(char::to_uppercase)),
        }
    }
    label
}

fn key(entry: Entry, keys: &Keys) -> &str {
    keys.get(entry.id).map_or(entry.default, String::as_str)
}

fn combination(k: &Keystroke) -> Option<String> {
    let m = k.modifiers;
    let function = k
        .key
        .strip_prefix('f')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (3..=12).contains(&n));
    let normal = k.key.len() == 1 && k.key.as_bytes()[0].is_ascii_alphanumeric()
        || matches!(k.key.as_str(), "pagedown" | "pageup");
    if m.platform || m.function || (!function && (!m.control || !normal)) || (function && m.alt) {
        return None;
    }
    let mut result = String::new();
    if m.control {
        result.push_str("ctrl-");
    }
    if m.alt {
        result.push_str("alt-");
    }
    if m.shift {
        result.push_str("shift-");
    }
    result.push_str(&k.key.to_ascii_lowercase());
    if matches!(
        result.as_str(),
        "ctrl-q"
            | "ctrl-w"
            | "ctrl-z"
            | "ctrl-shift-z"
            | "ctrl-y"
            | "ctrl-b"
            | "ctrl-i"
            | "ctrl-u"
            | "ctrl-x"
            | "ctrl-c"
            | "ctrl-v"
            | "ctrl-a"
            | "ctrl-0"
            | "ctrl-shift-i"
            | "ctrl-shift-u"
            | "ctrl-shift-c"
            | "ctrl-shift-v"
            | "ctrl-shift-x"
            | "ctrl-shift-a"
            | "ctrl-shift-y"
    ) {
        return None;
    }
    Some(result)
}

/// Treat edited configuration as untrusted. A broken set must not disable
/// the only way to reach a view, intercept normal typing or break Escape.
fn valid(keys: &Keys) -> bool {
    let mut seen = HashSet::new();
    ENTRIES.iter().all(|&entry| {
        let k = key(entry, keys);
        let parsed = Keystroke::parse_with_os(k, OperatingSystem::Linux);
        parsed.is_ok_and(|s| combination(&s).as_deref() == Some(k)) && seen.insert(k)
    })
}

// Older releases allowed all these keys to be assigned to other actions.
// Find a free key for the new action instead of discarding their shortcuts.
fn migrate_new_keys(keys: &mut Arc<Keys>) {
    for &entry in ENTRIES.iter().filter(|e| {
        matches!(
            e.id,
            "ToggleSplit"
                | "ReviewSpelling"
                | "PreviousIssue"
                | "ShowBackups"
                | "OpenAtlas"
                | "Progress"
                | "ShowComments"
                | "NewComment"
                | "ShowCommands"
                | "GoToDocument"
        )
    }) {
        if keys.contains_key(entry.id) || !keys.values().any(|s| s == entry.default) {
            continue;
        }
        if entry.id == "ToggleSplit" && !keys.values().any(|s| s == "ctrl-alt-d") {
            Arc::make_mut(keys).insert(entry.id.into(), "ctrl-alt-d".into());
            continue;
        }
        let free = ["ctrl-", "ctrl-shift-", "shift-"]
            .into_iter()
            .flat_map(|prefix| (3..=12).map(move |i| format!("{prefix}f{i}")))
            .find(|k| k != "shift-f10" && ENTRIES.iter().all(|&e| key(e, keys) != k));
        if let Some(k) = free {
            Arc::make_mut(keys).insert(entry.id.to_string(), k);
        }
    }
}

pub(crate) fn install(prefs: &mut Preferences, cx: &mut App) {
    migrate_new_keys(&mut prefs.shortcuts);
    if !valid(&prefs.shortcuts) {
        prefs.shortcuts = Arc::default();
    }
    // GPUI exposes the live map. Retain every unrelated binding, including
    // component bindings registered after initialization, in the same order.
    let owned = ENTRIES
        .iter()
        .map(|e| e.action_type)
        .collect::<HashSet<_>>();
    let mut bindings = cx
        .key_bindings()
        .borrow()
        .bindings()
        .filter(|b| !owned.contains(&b.action().as_any().type_id()))
        .cloned()
        .collect::<Vec<_>>();
    let scope = std::rc::Rc::new(KeyBindingContextPredicate::parse("Studio").unwrap());
    // Xfce and other desktops intercept Ctrl+Alt+D to show the desktop.
    // Keep the former binding as an alias only until either key is customized.
    if !prefs.shortcuts.contains_key("ToggleSplit")
        && !prefs.shortcuts.values().any(|s| s == "ctrl-alt-d")
    {
        bindings.push(KeyBinding::new("ctrl-alt-d", ToggleSplit, Some("Studio")));
    }
    for &entry in ENTRIES {
        let binding = KeyBinding::load(
            key(entry, &prefs.shortcuts),
            (entry.action)(),
            Some(std::rc::Rc::clone(&scope)),
            false,
            None,
            cx,
        )
        .expect("validated binding for a Studio action");
        bindings.push(binding);
    }
    cx.clear_key_bindings();
    cx.bind_keys(bindings);
}

impl Studio {
    fn shortcut(&self, action: impl Action) -> (&'static str, String) {
        let entry = ENTRIES
            .iter()
            .find(|e| e.action_type == std::any::Any::type_id(&action))
            .unwrap();
        (entry.title, text(key(*entry, &self.prefs.shortcuts)))
    }

    pub(super) fn tip(&self, action: impl Action) -> String {
        let (name, key) = self.shortcut(action);
        format!("{name} · {key}")
    }

    pub(super) fn exit_focus_label(&self) -> String {
        let (_, key) = self.shortcut(super::FocusMode);
        format!("Salir · {key}")
    }

    pub(super) fn shortcuts(&self, w: &mut Window, cx: &mut Context<Self>) {
        let owner = cx.weak_entity();
        dialog(&self.prefs, w, cx, move |keys, cx| {
            _ = owner.update(cx, |s, cx| {
                s.prefs.shortcuts = Arc::new(keys);
                install(&mut s.prefs, cx);
                s.save_preferences(cx);
                cx.notify();
            });
        });
    }
    pub(super) fn show_versions(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.review.is_some() {
            self.close_review(w, cx);
            if self.inspector.history && self.panels(w, cx).right {
                return;
            }
        }
        if self.in_trash(cx) {
            return;
        }
        if !self.panels(w, cx).right {
            self.toggle_panel(Side::Right, w, cx);
            if self.inspector.history {
                self.read_versions(w, cx);
                return;
            }
        }
        self.history(w, cx);
    }
}
struct Sheet {
    keys: Keys,
    group: usize,
    capture: Option<usize>,
    issue: Option<String>,
    _recorder: Subscription,
}

impl Sheet {
    fn stroke(&mut self, k: &Keystroke, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.capture else {
            return false;
        };
        if k.key == "escape" {
            self.capture = None;
            self.issue = None;
        } else if let Some(new) = combination(k) {
            if new == "shift-f10" {
                self.issue = Some("Mayús+F10 abre el menú de la palabra.".into());
            } else if let Some(occupied) = ENTRIES
                .iter()
                .find(|&&e| e.id != ENTRIES[ix].id && key(e, &self.keys) == new)
            {
                self.issue = Some(format!(
                    "Ya se usa en «{}». Prueba otra combinación.",
                    occupied.title
                ));
            } else {
                let entry = ENTRIES[ix];
                if entry.default == new {
                    self.keys.remove(entry.id);
                } else {
                    self.keys.insert(entry.id.into(), new);
                }
                self.issue = None;
                self.capture = None;
            }
        } else {
            self.issue =
                Some("Usa Ctrl con una letra o un número libre, o una tecla de F3 a F12.".into());
        }
        cx.notify();
        true
    }
    fn group(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.group = ix;
        self.capture = None;
        self.issue = None;
        cx.notify();
    }
}

impl Render for Sheet {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme();
        let room = w.viewport_size().height / w.rem_size();
        let compact = room < 24.;
        let count = ((room - 16.) / 2.625).floor().clamp(3., 11.);
        let mut rows = v_flex()
            .id(("shortcut-rows", self.group))
            .w_full()
            .flex_none()
            .when(!compact, |v| v.h(rems(2.625 * count - 0.25)))
            .pr_2()
            .gap_1();
        let row = |label| {
            h_flex()
                .w_full()
                .flex_none()
                .gap_2()
                .min_h(rems(2.375))
                .text_sm()
                .child(div().flex_1().min_w_0().child(label))
        };
        if self.group == 2 {
            for &(title, key) in FIXED {
                rows =
                    rows.child(row(title).child(div().text_color(t.muted_foreground).child(key)));
            }
        } else {
            for (i, &entry) in ENTRIES
                .iter()
                .enumerate()
                .filter(|(_, e)| e.group == self.group)
            {
                let active = self.capture == Some(i);
                let label = if active {
                    "Pulsa las teclas…".to_owned()
                } else {
                    text(key(entry, &self.keys))
                };
                rows = rows.child(
                    row(entry.title).child(
                        Button::new(("shortcut", i))
                            .outline()
                            .selected(active)
                            .min_w(rems(6.))
                            .accessibility_label(format!(
                                "Cambiar atajo de {} · {}",
                                entry.title, label
                            ))
                            .label(label)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.capture = (!active).then_some(i);
                                s.issue = None;
                                cx.notify();
                            })),
                    ),
                );
            }
        }
        v_flex()
            .gap_3()
            .child(
                h_flex().gap_1().children(
                    ["Vistas", "Proyecto", "Edición"]
                        .into_iter()
                        .enumerate()
                        .map(|(i, name)| {
                            Button::new(("key-group", i))
                                .ghost()
                                .selected(self.group == i)
                                .label(name)
                                .on_click(cx.listener(move |s, _, _, cx| s.group(i, cx)))
                        }),
                ),
            )
            .child(if compact {
                rows.into_any_element()
            } else {
                rows.overflow_y_scrollbar().into_any_element()
            })
            .child(
                h_flex()
                    .min_h(rems(2.45))
                    .gap_2()
                    .text_size(rems(0.815))
                    .text_color(if self.issue.is_some() {
                        t.danger
                    } else {
                        t.muted_foreground
                    })
                    .child(icon("keyboard"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(self.issue.clone().unwrap_or_else(|| {
                                if self.capture.is_some() {
                                    "Pulsa la combinación nueva o Esc para cancelar.".into()
                                } else if self.group == 2 {
                                    "La edición de texto conserva los atajos habituales.".into()
                                } else {
                                    "Selecciona un atajo para cambiarlo en el editor.".into()
                                }
                            })),
                    ),
            )
    }
}

pub(crate) fn dialog(
    prefs: &Preferences,
    w: &mut Window,
    cx: &mut App,
    commit: impl Fn(Keys, &mut App) + 'static,
) {
    let keys = (*prefs.shortcuts).clone();
    let window = w.window_handle();
    let sheet = cx.new(|cx: &mut Context<Sheet>| {
        let owner = cx.weak_entity();
        let recorder = cx.intercept_keystrokes(move |event, w, cx| {
            if w.window_handle() == window
                && owner
                    .update(cx, |s, cx| s.stroke(&event.keystroke, cx))
                    .unwrap_or(false)
            {
                w.prevent_default();
                cx.stop_propagation();
            }
        });
        Sheet {
            keys,
            group: 0,
            capture: None,
            issue: None,
            _recorder: recorder,
        }
    });
    let commit = std::rc::Rc::new(commit);
    w.open_dialog(cx, move |d, w, _| {
        let reset = sheet.clone();
        let sheet = sheet.clone();
        let save = std::rc::Rc::clone(&commit);
        d.centered()
            .title("Atajos de teclado")
            .w((w.rem_size() * 34.).min(w.viewport_size().width * 0.94))
            .child(sheet.clone())
            .footer(
                DialogFooter::new()
                    .child(
                        Button::new("defaults")
                            .ghost()
                            .label("Restablecer")
                            .on_click(move |_, _, cx| {
                                reset.update(cx, |s, cx| {
                                    s.keys.clear();
                                    s.group(s.group, cx);
                                })
                            }),
                    )
                    .child(
                        DialogAction::new()
                            .child(Button::new("apply-keys").primary().label("Listo")),
                    ),
            )
            .on_ok(move |_, _, cx| {
                let settings = sheet.read(cx);
                if settings.capture.is_some() {
                    return false;
                }
                let keys = settings.keys.clone();
                save(keys, cx);
                true
            })
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_labels_and_action_types_match_the_bindings() {
        for entry in ENTRIES {
            assert_eq!(entry.action_type, (entry.action)().as_any().type_id());
        }
        assert_eq!(text("ctrl-shift-d"), "Ctrl+Mayús+D");
        assert_eq!(text("alt-pageup"), "Alt+Re Pág");
        assert_eq!(text("pagedown"), "Av Pág");
        assert_eq!(text("f11"), "F11");
    }
    #[test]
    fn adding_review_keeps_previously_assigned_function_keys() {
        let mut keys = Arc::new(Keys::from([
            ("Cards".into(), "f3".into()),
            ("Outline".into(), "ctrl-4".into()),
            ("NewProject".into(), "ctrl-shift-m".into()),
            ("Save".into(), "ctrl-5".into()),
            ("NewFolder".into(), "ctrl-p".into()),
            ("OtherPane".into(), "ctrl-shift-p".into()),
            ("QuickSearch".into(), "ctrl-alt-b".into()),
            ("SaveCopy".into(), "shift-f3".into()),
        ]));
        migrate_new_keys(&mut keys);
        assert!(valid(&keys));
        assert_eq!(keys["Cards"], "f3");
        assert_eq!(keys["Outline"], "ctrl-4");
        assert_eq!(keys["NewProject"], "ctrl-shift-m");
        assert_eq!(keys["Save"], "ctrl-5");
        assert_eq!(keys["QuickSearch"], "ctrl-alt-b");
        assert_eq!(keys["SaveCopy"], "shift-f3");
        assert_ne!(keys["ReviewSpelling"], keys["PreviousIssue"]);
    }
    #[test]
    fn previously_customized_split_keys_stay_in_effect() {
        let mut keys = Arc::new(Keys::from([("SaveCopy".into(), "ctrl-shift-d".into())]));
        migrate_new_keys(&mut keys);
        assert!(valid(&keys));
        assert_eq!(keys["SaveCopy"], "ctrl-shift-d");
        assert_eq!(keys["ToggleSplit"], "ctrl-alt-d");
        Arc::make_mut(&mut keys).insert("ToggleSplit".into(), "f10".into());
        migrate_new_keys(&mut keys);
        assert_eq!(keys["ToggleSplit"], "f10");
    }
    #[test]
    fn default_bindings_are_valid_and_an_unsafe_or_duplicate_change_is_rejected() {
        let mut keys = Keys::new();
        assert!(valid(&keys));
        for invalid in [
            "x",
            "escape",
            "f7",
            "ctrl-c",
            "ctrl-shift-d",
            "ctrl-z",
            "ctrl-s",
            "f2",
            "ctrl-k g",
        ] {
            keys.insert("FocusMode".into(), invalid.into());
            assert!(!valid(&keys), "{invalid}");
        }
        keys.insert("FocusMode".into(), "f10".into());
        assert!(valid(&keys));
    }
}
