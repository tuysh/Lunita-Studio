//! Stream one scene at a time so compiling never fills the editing cache.
use super::{disk, sqlite};
use lunita_application::{Hit, Output, Result};
use lunita_domain::{Document, Id, Kind, Mark};
use rusqlite::Connection;
use std::{
    io::{BufWriter, Write},
    path::Path,
};

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn rich(body: &Document, format: Output) -> String {
    if format == Output::Plain {
        return body.text();
    }
    let mut result = String::new();
    for run in body.runs(0..body.len()) {
        let mut value = body.slice(run.range());
        if format == Output::Html {
            value = escape(&value);
        } else {
            value = value
                .replace('\\', "\\\\")
                .replace('*', "\\*")
                .replace('_', "\\_")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
        }
        for (mark, name, md) in [
            (Mark::Bold, "strong", "**"),
            (Mark::Italic, "em", "*"),
            (Mark::Strike, "s", "~~"),
            (Mark::Underline, "u", ""),
            (Mark::Highlight, "mark", ""),
        ] {
            if run.style().has(mark) {
                value = if format == Output::Html || md.is_empty() {
                    format!("<{name}>{value}</{name}>")
                } else {
                    format!("{md}{value}{md}")
                };
            }
        }
        result.push_str(&value);
    }
    result
}

pub(crate) fn compile(db: &Connection, path: &Path, format: Output) -> Result<()> {
    let (project, _) = sqlite::read_tree(db)?;
    let mut temp = sqlite::temporary(path)?;
    {
        let mut out = BufWriter::new(temp.as_file_mut());
        let title = project.title();
        match format {
            Output::Plain=>writeln!(out,"{title}\n"),
            Output::Markdown=>writeln!(out,"# {}\n",escape(title)),
            Output::Html=>writeln!(out,"<!doctype html><html lang=\"es\"><meta charset=\"utf-8\"><title>{0}</title><style>body{{max-width:66ch;margin:4em auto;padding:0 1em;font:19px/1.65 serif}}article{{white-space:pre-wrap}}h1,h2{{text-align:center}}</style><h1>{0}</h1>",escape(title)),
        }.map_err(disk)?;
        for id in project.subtree(Id::MANUSCRIPT) {
            let n = project.node(id).unwrap();
            if !n.details.compile {
                continue;
            }
            let doc = sqlite::read_body(db, id)?;
            if id == Id::MANUSCRIPT && doc.is_empty() {
                continue;
            }
            let title = &n.title;
            if id != Id::MANUSCRIPT {
                let level = if n.kind == Kind::Folder { 2 } else { 3 };
                match format {
                    Output::Plain => writeln!(out, "{title}\n"),
                    Output::Markdown => writeln!(out, "{} {}\n", "#".repeat(level), escape(title)),
                    Output::Html => writeln!(out, "<h{level}>{}</h{level}>", escape(title)),
                }
                .map_err(disk)?;
            }
            if !doc.is_empty() {
                let text = rich(&doc, format);
                if format == Output::Html {
                    writeln!(out, "<article>{text}</article>")
                } else {
                    writeln!(out, "{text}\n")
                }
                .map_err(disk)?;
            }
        }
        if format == Output::Html {
            writeln!(out, "</html>").map_err(disk)?;
        }
        out.flush().map_err(disk)?;
    }
    sqlite::publish(temp, path)
}

pub(crate) fn search(db: &Connection, query: &str) -> Result<Vec<Hit>> {
    let mut hits = Vec::new();
    let term = query.trim().to_lowercase();
    if term.is_empty() {
        return Ok(hits);
    }
    let (project, _) = sqlite::read_tree(db)?;
    let mut stmt = db
        .prepare_cached("SELECT text FROM bodies WHERE id=?1")
        .map_err(disk)?;
    for id in [Id::MANUSCRIPT, Id::RESEARCH]
        .into_iter()
        .flat_map(|root| project.subtree(root))
    {
        let node = project.node(id).unwrap();
        let metadata = [
            &node.title,
            &node.details.synopsis,
            &node.details.notes,
            &node.details.label,
        ]
        .into_iter()
        .find(|s| s.to_lowercase().contains(&term));
        let text = stmt
            .query_row([id.get()], |r| r.get::<_, String>(0))
            .map_err(disk)?;
        let folded = text.to_lowercase();
        if let Some(at) = folded.find(&term) {
            let offset = folded[..at].chars().count();
            let start = offset.saturating_sub(34);
            let mut preview = text
                .chars()
                .skip(start)
                .take(105)
                .collect::<String>()
                .replace('\n', " ");
            if start > 0 {
                preview.insert(0, '…');
            }
            hits.push(Hit {
                id,
                preview,
                offset: Some(offset),
                length: term.chars().count(),
            });
        } else if let Some(value) = metadata {
            hits.push(Hit {
                id,
                preview: value.chars().take(100).collect(),
                offset: None,
                length: 0,
            });
        }
        if hits.len() == 100 {
            break;
        }
    }
    Ok(hits)
}
