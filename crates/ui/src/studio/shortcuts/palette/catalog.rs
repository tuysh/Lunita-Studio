//! An on-demand index. Document entries contain titles, never manuscript text.
use super::super::{ENTRIES, Entry, Studio, key, text};
use super::{Choice, Go, PaletteKind};
use crate::studio::Mode;
use gpui_kit::App;
use lunita_domain::{Id, normalized};

fn fold(raw: &str) -> String {
    normalized(raw)
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' => 'a',
            'é' | 'è' => 'e',
            'í' | 'ì' => 'i',
            'ó' | 'ò' => 'o',
            'ú' | 'ü' | 'ù' => 'u',
            _ => c,
        })
        .collect()
}

struct Item {
    choice: Choice,
    title: String,
    synonyms: String,
}

#[derive(Default)]
pub(super) struct Index {
    items: Vec<Item>,
}

impl Index {
    fn add(&mut self, go: Go, title: &str, icon: &'static str, label: &str, aliases: &str) {
        let choice = Choice {
            go,
            title: title.to_owned(),
            label: label.to_owned(),
            icon,
        };
        self.items.push(Item {
            choice,
            title: fold(title),
            synonyms: fold(aliases),
        });
    }

    pub(super) fn build(s: &Studio, cx: &App) -> Self {
        let mut index = Self::default();
        for &entry in ENTRIES {
            if !available(s, entry, cx) {
                continue;
            }
            let (icon, aliases) = describe(entry);
            index.add(
                Go::Action(entry),
                entry.title,
                icon,
                &text(key(entry, &s.prefs.shortcuts)),
                aliases,
            );
        }
        index.add(
            Go::Keys,
            "Atajos de teclado",
            "keyboard",
            "F1",
            "personalizar teclas preferencias",
        );
        index.add(
            Go::Trash,
            "Abrir la papelera",
            "trash",
            "",
            "restaurar recuperar escenas borradas",
        );
        if !s.in_trash(cx) && !s.editor.read(cx).read_only(cx) {
            index.add(
                Go::Dictionary,
                "Diccionario de la historia",
                "book-open-text",
                "",
                "vocabulario ortografía palabras nombres propios",
            );
        }
        let p = &s.prefs;
        for (go, title, icon, enabled, aliases) in [
            (
                Go::Autocorrect,
                "Autocorregir al escribir",
                "spell-check",
                p.autocorrect,
                "autocorrector automático corregir ortografía",
            ),
            (
                Go::Spelling,
                "Subrayar al escribir",
                "spell-check",
                p.spelling,
                "ortografía errores avisos",
            ),
            (
                Go::Typewriter,
                "Máquina de escribir",
                "text-align-start",
                p.typewriter,
                "centrar línea desplazamiento",
            ),
            (
                Go::Motion,
                "Reducir movimiento",
                "sparkles",
                p.reduced_motion,
                "animación animaciones",
            ),
        ] {
            let state = if enabled { "Desactivar" } else { "Activar" };
            index.add(go, title, icon, state, &format!("{aliases} {state}"));
        }
        let p = s.book.read(cx).project();
        for root in [Id::MANUSCRIPT, Id::RESEARCH] {
            for id in p.subtree(root) {
                let Some(node) = p.node(id) else { continue };
                let parent = node
                    .parent
                    .and_then(|k| p.node(k))
                    .map_or("", |n| n.title.as_str());
                let icon = if node.is_folder() {
                    "folder"
                } else {
                    "file-text"
                };
                index.add(Go::Document(id), &node.title, icon, parent, parent);
            }
        }
        index
    }

    pub(super) fn choice(&self, i: usize) -> &Choice {
        &self.items[i].choice
    }

    pub(super) fn search(&self, raw: &str, kind: PaletteKind) -> Vec<usize> {
        let query = fold(raw.trim());
        let terms: Vec<_> = query.split_whitespace().collect();
        let mut found = Vec::new();
        for (i, item) in self.items.iter().enumerate() {
            let document = matches!(item.choice.go, Go::Document(_));
            if document != (kind == PaletteKind::Documents) {
                continue;
            }
            // Exact titles first. Keep tree order for equal scores and
            // prefer a direct title match over an alias or parent folder.
            let rank = if query.is_empty() || item.title == query {
                0
            } else if item.title.starts_with(&query) {
                1
            } else if item.title.contains(&query) {
                2
            } else if terms.iter().all(|t| item.title.contains(t)) {
                3
            } else if terms.iter().all(|t| {
                item.title.contains(t)
                    || item.synonyms.contains(t)
                    || (!document
                        && terms.len() > 1
                        && matches!(
                            *t,
                            "a" | "el"
                                | "en"
                                | "al"
                                | "los"
                                | "las"
                                | "un"
                                | "una"
                                | "de"
                                | "del"
                                | "la"
                        ))
            }) {
                4
            } else {
                continue;
            };
            found.push((rank, i));
        }
        found.sort_unstable();
        found.into_iter().map(|(_, i)| i).collect()
    }
}

fn available(s: &Studio, entry: Entry, cx: &App) -> bool {
    let trash = s.in_trash(cx);
    let e = s.editor.read(cx);
    match entry.id {
        "GoToDocument" | "ShowCommands" => false,
        "OtherPane" => s.split.is_some(),
        "Write" | "Outline" | "Cards" | "OpenAtlas" | "FocusMode" | "ShowVersions"
        | "ToggleInspector" | "ToggleContinuous" | "ToggleSplit" => !trash,
        "ReviewSpelling" | "PreviousIssue" | "ReplaceText" => !trash && !e.read_only(cx),
        "NewComment" => {
            s.plan.mode == Mode::Write && !trash && !e.read_only(cx) && !e.position().is_empty()
        }
        "FindText" => !crate::studio::trash::list_view(s.book.read(cx)),
        _ => true,
    }
}

fn describe(entry: Entry) -> (&'static str, &'static str) {
    match entry.id {
        "Write" => ("feather", "editor texto redactar"),
        "Cards" => ("layout-grid", "tablero tarjetas corcho"),
        "Outline" => ("list", "tabla estructura capítulos partes"),
        "OpenAtlas" => (
            "compass",
            "personajes lugares escenarios tramas mapa relaciones",
        ),
        "Progress" => (
            "chart-no-axes-column",
            "temporizador cronómetro sesión tiempo metas diarias historial estadísticas palabras",
        ),
        "ToggleBinder" => ("panel-left", "barra lateral árbol izquierdo"),
        "ToggleInspector" => ("panel-right", "panel derecho sinopsis notas"),
        "FocusTree" => ("folder", "organizar carpetas árbol"),
        "ShowVersions" => ("rotate-ccw-clock", "historial versiones recuperar comparar"),
        "ShowComments" => (
            "message-square-text",
            "anotaciones pasajes pendientes resolver resueltos",
        ),
        "NewComment" => (
            "message-square-plus",
            "añadir comentario anotar pasaje fragmento",
        ),
        "ToggleContinuous" => ("book-open-text", "manuscrito lectura sin cortes"),
        "ToggleSplit" => ("columns-2", "pantalla dos paneles vista dividida"),
        "OtherPane" => ("columns-2", "alternar vista dividida"),
        "FocusMode" => ("focus", "zen pantalla completa sin distracciones"),
        "ToggleTheme" => ("sparkles", "claro oscuro noche día color"),
        "ReturnHome" => ("house", "historias recientes cerrar proyecto"),
        "NewProject" => ("book-plus", "crear proyecto plantilla novela relato"),
        "OpenProject" => ("folder", "proyecto lun archivo"),
        "ImportBook" => (
            "file-input",
            "abrir convertir word docx txt rtf scrivener openwriting",
        ),
        "Save" => ("save", "escribir disco"),
        "SaveCopy" => ("save", "duplicar guardar como proyecto"),
        "ShowBackups" => (
            "shield-check",
            "recuperar restaurar copia automática respaldo backup",
        ),
        "Compile" => (
            "book-up",
            "exportar word epub docx libro publicar html markdown txt capítulos",
        ),
        "NewScene" => ("file-plus", "añadir crear capítulo documento"),
        "NewFolder" => ("folder-plus", "añadir crear parte"),
        "NextScene" => ("arrow-right", "avanzar"),
        "PreviousScene" => ("arrow-left", "retroceder"),
        "QuickSearch" => ("search", "encontrar texto manuscrito completo global"),
        "FindText" => ("search", "encontrar texto"),
        "ReplaceText" => ("search", "sustituir todos regex"),
        "ReviewSpelling" => (
            "spell-check",
            "corregir corrector ortografía errores repeticiones",
        ),
        "PreviousIssue" => ("spell-check", "ortografía error"),
        _ => ("keyboard", ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_prefers_titles_supports_synonyms_and_preserves_enye() {
        let mut i = Index::default();
        i.add(
            Go::Document(Id::new(10)),
            "El faro",
            "file-text",
            "La isla",
            "La isla",
        );
        i.add(
            Go::Document(Id::new(11)),
            "Faro",
            "file-text",
            "El puerto",
            "El puerto",
        );
        i.add(
            Go::Document(Id::new(12)),
            "Una peña",
            "file-text",
            "La isla",
            "La isla",
        );
        i.add(
            Go::Dictionary,
            "Diccionario",
            "book-open-text",
            "",
            "ortografía",
        );
        i.add(Go::Keys, "Compilar", "book-up", "", "exportar docx word");
        let docs = PaletteKind::Documents;
        assert_eq!(i.search("faro", docs), vec![1, 0]);
        assert_eq!(i.search("puerto faro", docs), vec![1]);
        assert_eq!(i.search("pen\u{303}a", docs), vec![2]);
        assert!(i.search("pena", docs).is_empty());
        assert_eq!(i.search("a la isla", docs), vec![0, 2]);
        assert!(i.search("word", docs).is_empty());
        assert_eq!(i.search("Exportar a Word", PaletteKind::Commands), vec![4]);
        assert_eq!(i.search("ORTOGRAFIA", PaletteKind::Commands), vec![3]);
    }
}
