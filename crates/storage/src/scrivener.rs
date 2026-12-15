//! Text-only import of unpacked Scrivener project folders.
//! Never follow paths supplied by XML. Only known file names inside Files
//! are considered. The caller receives an independent native project.
use crate::{disk, rtf, sqlite};
use lunita_application::{Failure, ImportReport, Result};
use lunita_domain::{Details, Document, Id, Kind, Project, Status};
use roxmltree::{Node as Xml, ParsingOptions};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
};

const MIB: u64 = 1024 * 1024;

pub(crate) fn accepts(path: &Path) -> bool {
    extension(path, "scriv") || extension(path, "scrivx")
}

fn extension(path: &Path, ext: &str) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

fn invalid() -> Failure {
    Failure::Message("No se pudo leer la estructura del proyecto de Scrivener.".into())
}

fn manifest_path(source: &Path) -> Result<PathBuf> {
    if extension(source, "scrivx") {
        return Ok(source.to_owned());
    }
    let mut paths = vec![];
    for entry in fs::read_dir(source).map_err(disk)? {
        let path = entry.map_err(disk)?.path();
        if extension(&path, "scrivx") {
            paths.push(path);
        }
    }
    if paths.len() == 1 {
        return Ok(paths.pop().unwrap());
    }
    Err(Failure::Message(
        "Selecciona el archivo .scrivx dentro de la carpeta .scriv.".into(),
    ))
}

/// Refuse links in every component of a project-relative path, including
/// directories. Missing optional files are ordinary empty documents.
fn inspect(path: &Path, directory: bool) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if (directory && m.is_dir()) || (!directory && m.is_file()) => Ok(true),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(disk(e)),
        _ => Err(Failure::Message(
            "Falta un archivo normal en el proyecto. Comprueba que no haya enlaces simbólicos."
                .into(),
        )),
    }
}

fn optional(path: &Path, limit: u64) -> Result<Option<Vec<u8>>> {
    if !inspect(path, false)? {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(disk)?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(disk)?;
    if bytes.len() as u64 > limit {
        return Err(Failure::Message(format!(
            "El archivo «{}» supera el límite de {} MiB por documento.",
            path.display(),
            limit / MIB
        )));
    }
    Ok(Some(bytes))
}

fn valid_key(key: &str, modern: bool) -> bool {
    if !modern {
        return !key.is_empty() && key.len() <= 20 && key.bytes().all(|b| b.is_ascii_digit());
    }
    key.len() == 36
        && key.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

struct Files {
    base: PathBuf,
    modern: bool,
    directories: BTreeMap<String, PathBuf>,
}

impl Files {
    fn new(folder: &Path, modern: bool) -> Result<Self> {
        let files = folder.join("Files");
        let base = files.join(if modern { "Data" } else { "Docs" });
        if !inspect(&files, true)? || !inspect(&base, true)? {
            return Err(Failure::Message(
                "Abre el proyecto completo con la carpeta Files junto al archivo .scrivx.".into(),
            ));
        }
        let mut directories = BTreeMap::new();
        if modern {
            for entry in fs::read_dir(&base).map_err(disk)? {
                let entry = entry.map_err(disk)?;
                if let Ok(key) = entry.file_name().into_string()
                    && valid_key(&key, true)
                    && directories
                        .insert(key.to_ascii_lowercase(), entry.path())
                        .is_some()
                {
                    return Err(invalid());
                }
            }
        }
        Ok(Self {
            base,
            modern,
            directories,
        })
    }
    fn load(&self, item: &Source, details: &mut Details) -> Result<Document> {
        let key = &item.key;
        let (body, notes, synopsis) = if self.modern {
            let Some(dir) = self.directories.get(key) else {
                return Ok(Document::default());
            };
            if !inspect(dir, true)? {
                return Err(invalid());
            }
            (
                dir.join("content.rtf"),
                dir.join("notes.rtf"),
                dir.join("synopsis.txt"),
            )
        } else {
            (
                self.base.join(format!("{key}.rtf")),
                self.base.join(format!("{key}_notes.rtf")),
                self.base.join(format!("{key}_synopsis.txt")),
            )
        };
        if let Some(data) = optional(&synopsis, 4 * MIB)? {
            let text = std::str::from_utf8(&data).map_err(|_| invalid())?;
            details.synopsis = text
                .trim_start_matches('\u{feff}')
                .trim_end_matches(['\r', '\n'])
                .replace("\r\n", "\n");
        }
        if let Some(data) = optional(&notes, 4 * MIB)? {
            let note = rtf::read(&data)?.text();
            if !note.is_empty() {
                if !details.notes.is_empty() {
                    details.notes.push_str("\n\n");
                }
                details.notes.push_str(&note);
            }
        }
        if item.prose
            && let Some(data) = optional(&body, 64 * MIB)?
        {
            return rtf::read(&data);
        }
        Ok(Document::default())
    }
}

struct Source {
    key: String,
    prose: bool,
}

fn child<'a, 'i>(node: Xml<'a, 'i>, tag: &str) -> Option<Xml<'a, 'i>> {
    node.children().find(|n| n.has_tag_name(tag))
}
fn text<'a>(element: Option<Xml<'a, '_>>) -> Option<&'a str> {
    element?.text().map(str::trim).filter(|s| !s.is_empty())
}
fn goal(node: Option<Xml<'_, '_>>) -> u32 {
    node.filter(|v| v.attribute("Type") == Some("Words"))
        .and_then(|n| text(Some(n)))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

fn status(name: &str) -> Status {
    let s = name.to_lowercase();
    if ["done", "final", "complet", "termin", "finished"]
        .iter()
        .any(|w| s.contains(w))
    {
        Status::Finished
    } else if ["revis", "review", "edit"].iter().any(|w| s.contains(w)) {
        Status::Review
    } else if ["draft", "borrador", "progress", "progreso"]
        .iter()
        .any(|w| s.contains(w))
    {
        Status::Draft
    } else {
        Status::Idea
    }
}

fn names<'a>(root: Xml<'a, '_>, area: &str, tag: &str) -> BTreeMap<&'a str, &'a str> {
    let Some(table) = child(root, area) else {
        return BTreeMap::new();
    };
    table
        .descendants()
        .filter(|n| n.has_tag_name(tag))
        .filter_map(|n| Some((n.attribute("ID").filter(|id| *id != "-1")?, text(Some(n))?)))
        .collect()
}

pub(crate) fn import(source: &Path, destination: &Path) -> Result<ImportReport> {
    let manifest = manifest_path(source)?;
    let folder = manifest.parent().ok_or_else(invalid)?;
    let folder = if folder.as_os_str().is_empty() {
        Path::new(".")
    } else {
        folder
    };
    if extension(folder, "scriv") {
        let parent = destination
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        if parent
            .canonicalize()
            .map_err(disk)?
            .starts_with(folder.canonicalize().map_err(disk)?)
        {
            return Err(Failure::Message(
                "Guarda la copia .lun fuera de la carpeta .scriv del original.".into(),
            ));
        }
    }
    let data = optional(&manifest, 24 * MIB)?.ok_or_else(invalid)?;
    let xml = std::str::from_utf8(&data).map_err(|_| invalid())?;
    let tree = roxmltree::Document::parse_with_options(
        xml,
        ParsingOptions {
            allow_dtd: false,
            nodes_limit: 1_000_000,
            ..Default::default()
        },
    )
    .map_err(|_| invalid())?;
    let root = tree.root_element();
    if !root.has_tag_name("ScrivenerProject") {
        return Err(invalid());
    }
    let modern = match root.attribute("Version") {
        Some("2.0") => true,
        Some("1.0") => false,
        _ => {
            return Err(Failure::Message(
                "Solo se admite la estructura de texto de Scrivener 2 y 3.".into(),
            ));
        }
    };
    let binder = child(root, "Binder").ok_or_else(invalid)?;
    let labels = names(root, "LabelSettings", "Label");
    let statuses = names(root, "StatusSettings", "Status");
    let title = manifest
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Historia importada");
    let mut project = Project::new(title)?;
    project.set_goal(goal(
        child(root, "ProjectTargets").and_then(|t| child(t, "DraftTarget")),
    ));
    let mut sources = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut stack = binder
        .children()
        .rev()
        .filter(|n| n.has_tag_name("BinderItem"))
        .map(|n| (n, None))
        .collect::<Vec<_>>();
    let mut first = None;
    while let Some((item, parent)) = stack.pop() {
        let external = item
            .attribute(if modern { "UUID" } else { "ID" })
            .ok_or_else(invalid)?;
        if !valid_key(external, modern) || !seen.insert(external.to_ascii_lowercase()) {
            return Err(invalid());
        }
        let tag = item.attribute("Type").ok_or_else(invalid)?;
        let title = text(child(item, "Title")).unwrap_or("Sin título");
        let children = child(item, "Children");
        let folder = tag.ends_with("Folder")
            || children.is_some_and(|v| v.children().any(|n| n.has_tag_name("BinderItem")));
        let id = match (parent, tag) {
            (None, "DraftFolder") => Id::MANUSCRIPT,
            (None, "ResearchFolder") => Id::RESEARCH,
            (None, "TrashFolder") => Id::TRASH,
            (Some(_), "DraftFolder" | "ResearchFolder" | "TrashFolder") => return Err(invalid()),
            _ => project.add(
                parent.unwrap_or(Id::RESEARCH),
                if folder { Kind::Folder } else { Kind::Text },
                title,
            )?,
        };
        let prose = tag == "Text" || tag.ends_with("Folder");
        if tag == "Text" && project.root(id) == Some(Id::MANUSCRIPT) {
            first.get_or_insert(id);
        }
        if sources
            .insert(
                id,
                Source {
                    key: external.to_ascii_lowercase(),
                    prose,
                },
            )
            .is_some()
        {
            return Err(invalid());
        }
        let details = project.details_mut(id)?;
        if let Some(meta) = child(item, "MetaData") {
            details.label = text(child(meta, "LabelID"))
                .and_then(|k| labels.get(k))
                .copied()
                .unwrap_or_default()
                .to_owned();
            if let Some(name) = text(child(meta, "StatusID")).and_then(|k| statuses.get(k)) {
                details.status = status(name);
            }
            details.compile = !text(child(meta, "IncludeInCompile"))
                .is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "no" | "false" | "0"));
        }
        let target = child(item, "TextSettings")
            .or_else(|| child(item, "MetaData").and_then(|m| child(m, "TextSettings")));
        details.goal = goal(target.and_then(|t| child(t, "Target")));
        if !prose {
            details.notes = format!(
                "El recurso «{title}» ({tag}) se conserva en el proyecto original de Scrivener."
            );
            details.compile = false;
        }
        if let Some(children) = children {
            stack.extend(
                children
                    .children()
                    .rev()
                    .filter(|n| n.has_tag_name("BinderItem"))
                    .map(|item| (item, Some(id))),
            );
        }
    }
    if !sources.contains_key(&Id::MANUSCRIPT) {
        return Err(invalid());
    }
    let files = Files::new(folder, modern)?;
    let mut report = ImportReport::default();
    sqlite::create_stream(
        destination,
        &project,
        first.unwrap_or(Id::MANUSCRIPT),
        |id, details| {
            let Some(source) = sources.get(&id) else {
                return Ok(Document::default());
            };
            let item = project.node(id).ok_or_else(invalid)?;
            let body = files.load(source, details).map_err(|err| {
                Failure::Message(format!("No se pudo importar «{}». {err}", item.title))
            })?;
            if !source.prose {
                report.external_resources += 1;
            } else if !body.is_empty() {
                report.nonempty += 1;
            } else if !item.is_folder() {
                report.empty += 1;
            }
            Ok(body)
        },
    )?;
    Ok(report)
}
