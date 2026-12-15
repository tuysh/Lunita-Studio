//! Read-only import. The destination is always a new, independently validated file.
use super::{disk, library::initial, sqlite};
use lunita_application::{Capture, Failure, Result, WriteBatch};
use lunita_domain::{Document, Id, Kind, Mark, Project, Span, Status, Style};
use rusqlite::OptionalExtension;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub(crate) fn read(source: &Path) -> Result<WriteBatch> {
    if source
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("txt") || ext.eq_ignore_ascii_case("rtf"))
    {
        let title = source
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Manuscrito");
        let body = if source
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("rtf"))
        {
            super::rtf::read(&fs::read(source).map_err(disk)?)?
        } else {
            let text = fs::read_to_string(source).map_err(disk)?;
            let text = text
                .trim_start_matches('\u{feff}')
                .replace("\r\n", "\n")
                .replace('\r', "\n");
            Document::from(text.as_str())
        };
        let mut p = Project::new(title)?;
        let active = p.add(Id::MANUSCRIPT, Kind::Text, title)?;
        return initial(p, active, BTreeMap::from([(active, body)]));
    }
    let db = sqlite::connection(source, false)?;
    if sqlite::signature(&db)? != sqlite::LEGACY {
        return Err(Failure::Foreign);
    }
    let schema: i32 = db
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(disk)?;
    if !matches!(schema, 1 | 2) {
        return Err(Failure::Future);
    }
    let json: String = db
        .query_row("SELECT json FROM manifest WHERE id=1", [], |r| r.get(0))
        .map_err(disk)?;
    let manifest = parse(&json)?;
    if manifest["format"] != "openwriting.project" {
        return Err(Failure::Foreign);
    }
    let mut project = Project::new(manifest["title"].as_str().unwrap_or("Manuscrito"))?;
    project.set_goal(goal(&manifest["targets"]["draftWordTarget"]));
    let mut map = BTreeMap::<String, Id>::new();
    let mut active = None;
    let mut content = BTreeMap::new();
    let mut snapshots = vec![];
    let mut system = BTreeSet::new();
    let mut pending = manifest["roots"]
        .as_array()
        .ok_or(Failure::Corrupt)?
        .iter()
        .rev()
        .map(|entry| (entry, None))
        .collect::<Vec<_>>();
    while let Some((item, parent)) = pending.pop() {
        let key = item["id"].as_str().ok_or(Failure::Corrupt)?;
        let title = item["title"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Sin título");
        let children = item["children"].as_array().ok_or(Failure::Corrupt)?;
        let kind = if item["kind"] == "folder" || !children.is_empty() {
            Kind::Folder
        } else {
            Kind::Text
        };
        let id = if let Some(parent) = parent {
            project.add(parent, kind, title)?
        } else {
            let root = match item["rootRole"].as_str() {
                Some("draft") => Id::MANUSCRIPT,
                Some("research") => Id::RESEARCH,
                Some("trash") => Id::TRASH,
                None => project.add(Id::RESEARCH, Kind::Folder, title)?,
                _ => return Err(Failure::Corrupt),
            };
            if root.is_root() && !system.insert(root) {
                return Err(Failure::Corrupt);
            }
            root
        };
        if map.insert(key.into(), id).is_some() {
            return Err(Failure::Corrupt);
        }
        if kind == Kind::Text && project.root(id) == Some(Id::MANUSCRIPT) {
            active.get_or_insert(id);
        }
        let d = project.details_mut(id)?;
        let meta = &item["metadata"];
        d.synopsis = meta["synopsis"].as_str().unwrap_or_default().into();
        d.notes = meta["notes"].as_str().unwrap_or_default().into();
        d.goal = goal(&meta["wordTarget"]);
        d.compile = meta["includeInCompile"].as_bool().unwrap_or(true);
        let lookup = |list: &str, id: &Value| {
            manifest[list].as_array()?.iter().find(|v| v["id"] == *id)?["name"].as_str()
        };
        d.label = lookup("labels", &meta["labelId"])
            .unwrap_or_default()
            .into();
        let status = lookup("statuses", &meta["statusId"])
            .unwrap_or_default()
            .to_lowercase();
        d.status = if status.contains("final") {
            Status::Finished
        } else if status.contains("revis") {
            Status::Review
        } else if status.is_empty() {
            Status::Idea
        } else {
            Status::Draft
        };
        if let Some(name) = item["resourceName"].as_str() {
            d.notes.push_str(&format!(
                "\nArchivo conservado en el proyecto de origen — {name}"
            ));
        }
        let document: Option<String> = db
            .query_row("SELECT json FROM documents WHERE item_id=?1", [key], |r| {
                r.get(0)
            })
            .optional()
            .map_err(disk)?;
        if let Some(json) = document {
            content.insert(id, delta(key, &json)?.1);
        }
        let mut versions = db
            .prepare_cached("SELECT json FROM snapshots WHERE item_id=?1 ORDER BY rowid")
            .map_err(disk)?;
        for row in versions
            .query_map([key], |r| r.get::<_, String>(0))
            .map_err(disk)?
        {
            let (name, body) = delta(key, &row.map_err(disk)?)?;
            snapshots.push(Capture {
                item: id,
                name,
                body,
            });
        }
        pending.extend(children.iter().rev().map(|child| (child, Some(id))));
    }
    if system.len() != 3 {
        return Err(Failure::Corrupt);
    }
    let mut batch = initial(project, active.unwrap_or(Id::MANUSCRIPT), content)?;
    batch.captures = snapshots;
    Ok(batch)
}

fn goal(v: &Value) -> u32 {
    v.as_u64()
        .and_then(|w| w.try_into().ok())
        .unwrap_or_default()
}

fn parse(json: &str) -> Result<Value> {
    let value: Value = serde_json::from_str(json).map_err(|_| Failure::Corrupt)?;
    match value["formatVersion"].as_u64() {
        Some(1) => Ok(value),
        Some(2..) => Err(Failure::Future),
        _ => Err(Failure::Corrupt),
    }
}

fn delta(key: &str, json: &str) -> Result<(String, Document)> {
    let value = parse(json)?;
    if value["itemId"] != key {
        return Err(Failure::Corrupt);
    }
    let mut text = String::new();
    let mut spans = Vec::new();
    let mut chars = 0;
    for op in value["ops"].as_array().ok_or(Failure::Corrupt)? {
        let start = chars;
        let added = match &op["insert"] {
            Value::String(s) => s.clone(),
            Value::Object(_) => "[Objeto en el archivo original]".into(),
            _ => return Err(Failure::Corrupt),
        };
        text.push_str(&added);
        chars += added.chars().count();
        let mut style = Style::default();
        for (name, mark) in [
            ("bold", Mark::Bold),
            ("italic", Mark::Italic),
            ("underline", Mark::Underline),
            ("strike", Mark::Strike),
        ] {
            if op["attributes"][name] == true {
                style = style.with(mark, true);
            }
        }
        if style.bits() != 0 && start < chars {
            spans.push(Span::new(start..chars, style));
        }
    }
    if text.ends_with('\n') {
        text.pop();
        chars -= 1;
        if let Some(span) = spans.pop_if(|span| span.range().end > chars)
            && span.range().start < chars
        {
            spans.push(Span::new(span.range().start..chars, span.style()));
        }
    }
    let body = Document::from_parts(&text, spans).map_err(|_| Failure::Corrupt)?;
    Ok((
        value["title"]
            .as_str()
            .unwrap_or("Versión importada")
            .to_owned(),
        body,
    ))
}
