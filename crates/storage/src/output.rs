//! Every format streams the same selection of scenes into a new temporary
//! file. Publish only after the last ZIP entry and the file are durable.
mod docx;
mod epub;
pub(crate) mod pdf;

use super::{disk, sqlite};
use lunita_application::{Edition, Failure, Output, Result, Section};
use lunita_domain::{Document, Illustration, Mark, PictureAlignment, PictureFormat, Style};
use rusqlite::Connection;
use std::{
    borrow::Cow,
    fs::File,
    io::{self, BufWriter, Write},
    path::Path,
};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

type Archive<'f> = ZipWriter<BufWriter<&'f mut File>>;

fn entry(zip: &mut Archive<'_>, name: &str, content: &str) -> Result<()> {
    let method = if name == "mimetype" {
        CompressionMethod::Stored
    } else {
        CompressionMethod::Deflated
    };
    zip.start_file(
        name,
        SimpleFileOptions::default().compression_method(method),
    )
    .map_err(disk)?;
    zip.write_all(content.as_bytes()).map_err(disk)
}

const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>"#;

fn escape(s: &str) -> Cow<'_, str> {
    let mut out = String::new();
    let mut start = 0;
    for (i, c) in s.char_indices() {
        let escaped = match c {
            '<' => "&lt;",
            '>' => "&gt;",
            '&' => "&amp;",
            '\t' | '\n' | '\r' => continue,
            '\0'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => "�",
            _ => continue,
        };
        out.push_str(&s[start..i]);
        out.push_str(escaped);
        start = i + c.len_utf8();
    }
    if start == 0 {
        return Cow::Borrowed(s);
    }
    out.push_str(&s[start..]);
    Cow::Owned(out)
}

// Preserve paragraph and empty-line boundaries even when the style spans
// several paragraphs or a new run starts immediately after a line break.
enum Fragment<'a> {
    Break,
    Text(&'a str, Style),
    Picture(&'a Illustration),
}

fn emit_text(
    value: &str,
    style: Style,
    emit: &mut impl FnMut(Fragment<'_>) -> io::Result<()>,
) -> io::Result<()> {
    for (index, text) in value.split('\n').enumerate() {
        if index != 0 {
            emit(Fragment::Break)?;
        }
        if !text.is_empty() {
            emit(Fragment::Text(text, style))?;
        }
    }
    Ok(())
}

fn fragments(
    doc: &Document,
    mut emit: impl FnMut(Fragment<'_>) -> io::Result<()>,
) -> io::Result<()> {
    for run in doc.runs(0..doc.len()) {
        let range = run.range();
        let mut start = range.start;
        for (&pos, image) in doc.pictures().range(range.clone()) {
            emit_text(&doc.slice(start..pos), run.style(), &mut emit)?;
            emit(Fragment::Picture(image))?;
            start = pos + 1;
        }
        emit_text(&doc.slice(start..range.end), run.style(), &mut emit)?;
    }
    Ok(())
}

// ZIP members can't be interleaved. Remember just the keys encountered in
// public sections; stream one payload at a time after closing the XML part.
#[derive(Default)]
struct Media(std::collections::BTreeMap<[u8; 32], (usize, PictureFormat)>);
impl Media {
    fn id(&mut self, picture: &Illustration) -> usize {
        let next = self.0.len() + 1;
        self.0
            .entry(*picture.key())
            .or_insert((next, picture.format))
            .0
    }
    fn write(&self, db: &Connection, out: &mut Archive<'_>, dir: &str) -> Result<()> {
        for (key, (id, format)) in &self.0 {
            out.start_file(
                format!("{dir}/figure{id}.{}", format.extension()),
                SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
            )
            .map_err(disk)?;
            let mut stmt = db
                .prepare_cached("SELECT data FROM pictures WHERE key=?1 AND length(data)<=?2")
                .map_err(disk)?;
            let mut rows = stmt
                .query(rusqlite::params![key, crate::pictures::STORED])
                .map_err(disk)?;
            let row = rows.next().map_err(disk)?.ok_or(Failure::Corrupt)?;
            out.write_all(row.get_ref(0).map_err(disk)?.as_blob().map_err(disk)?)
                .map_err(disk)?;
        }
        Ok(())
    }
}

fn picture_css(image: &Illustration) -> String {
    let width = image
        .layout
        .width()
        .map_or_else(|| "auto".to_owned(), |p| format!("{p}%"));
    let margin = match image.layout.alignment {
        PictureAlignment::Left => "0 auto 0 0",
        PictureAlignment::Center => "0 auto",
        PictureAlignment::Right => "0 0 0 auto",
    };
    format!("display:block;width:{width};max-width:100%;height:auto;margin:{margin}")
}

fn rich(text: &str, style: Style, format: Output) -> String {
    let mut value = escape(text).into_owned();
    if format == Output::Markdown {
        value = value
            .replace('\\', "\\\\")
            .replace('*', "\\*")
            .replace('_', "\\_")
            .replace('[', "\\[")
            .replace(']', "\\]")
            .replace('~', "\\~");
    }
    for (mark, name, md) in [
        (Mark::Bold, "strong", "**"),
        (Mark::Italic, "em", "*"),
        (Mark::Strike, "s", "~~"),
        (Mark::Underline, "u", ""),
        (Mark::Highlight, "mark", ""),
    ] {
        if style.has(mark) {
            value = if format == Output::Markdown && !md.is_empty() {
                format!("{md}{value}{md}")
            } else {
                format!("<{name}>{value}</{name}>")
            };
        }
    }
    value
}

struct Book<'a> {
    db: &'a Connection,
    title: &'a str,
    author: &'a str,
    sections: Vec<Section<'a>>,
}

impl Book<'_> {
    fn text(&self, out: &mut impl Write, format: Output) -> Result<()> {
        let (title, author) = (self.title, self.author);
        match format {
            Output::Plain => writeln!(out, "{title}\n"),
            Output::Markdown => writeln!(out, "# {}\n", rich(title, Style::default(), format)),
            Output::Html => writeln!(out, r#"<!doctype html><html lang="es"><head><meta charset="utf-8"><title>{0}</title><style>body{{max-width:66ch;margin:4em auto;padding:0 1em;font:19px/1.65 serif}}article{{white-space:pre-wrap}}h1,h2,.author{{text-align:center}}</style></head><body><h1>{0}</h1>"#, escape(title)),
            _ => unreachable!(),
        }.map_err(disk)?;
        if !author.is_empty() {
            match format {
                Output::Html => writeln!(out, r#"<p class="author">{}</p>"#, escape(author)),
                Output::Markdown => writeln!(out, "{}\n", rich(author, Style::default(), format)),
                _ => writeln!(out, "{author}\n"),
            }
            .map_err(disk)?;
        }
        for s in &self.sections {
            if let Some(heading) = s.heading {
                let level = (s.depth + 1).min(6);
                match format {
                    Output::Plain => writeln!(out, "{heading}\n"),
                    Output::Markdown => writeln!(
                        out,
                        "{} {}\n",
                        "#".repeat(level),
                        rich(heading, Style::default(), format)
                    ),
                    _ => writeln!(out, "<h{level}>{}</h{level}>", escape(heading)),
                }
                .map_err(disk)?;
            } else if s.separator {
                writeln!(
                    out,
                    "{}",
                    if format == Output::Html {
                        "<hr>"
                    } else {
                        "* * *\n"
                    }
                )
                .map_err(disk)?;
            }
            let doc = sqlite::read_body(self.db, s.node.id)?;
            if doc.is_empty() {
                continue;
            }
            if format == Output::Plain && doc.pictures().is_empty() {
                for chunk in doc.chunks() {
                    out.write_all(chunk.as_bytes()).map_err(disk)?;
                }
                writeln!(out, "\n").map_err(disk)?;
            } else {
                if format == Output::Html {
                    write!(out, "<article>").map_err(disk)?;
                }
                fragments(&doc, |fragment| match fragment {
                    Fragment::Break => writeln!(out),
                    Fragment::Text(text, _) if format==Output::Plain => out.write_all(text.as_bytes()),
                    Fragment::Text(text, style) => write!(out, "{}", rich(text, style, format)),
                    Fragment::Picture(image) => {
                        use base64::{display::Base64Display, engine::general_purpose::STANDARD};
                        let data=Base64Display::new(image.bytes(), &STANDARD);
                        let mime=image.format.mime();
                        match format {
                            Output::Plain=>write!(out,"[Imagen]"),
                            Output::Markdown if image.layout == Default::default()=>write!(out,"![Ilustración](data:{mime};base64,{data})"),
                            _=>write!(out,r#"<img style="{}" alt="Ilustración" src="data:{mime};base64,{data}">"#,picture_css(image)),
                        }
                    }
                })
                .map_err(disk)?;
                writeln!(
                    out,
                    "{}",
                    if format == Output::Html {
                        "</article>"
                    } else {
                        "\n"
                    }
                )
                .map_err(disk)?;
            }
        }
        if format == Output::Html {
            writeln!(out, "</body></html>").map_err(disk)?;
        }
        Ok(())
    }
}

pub(crate) fn compile(
    db: &Connection,
    path: &Path,
    edition: &Edition,
    design: &lunita_application::BookDesign,
) -> Result<()> {
    let (project, _) = sqlite::read_tree(db)?;
    let book = Book {
        db,
        title: project.title(),
        author: edition.author.trim(),
        sections: edition.sections(&project),
    };
    if book.sections.is_empty() {
        return Err(Failure::Message(
            "Marca al menos una escena para exportar.".into(),
        ));
    }
    let mut temp = sqlite::temporary(path)?;
    if edition.format == Output::Pdf {
        pdf::write(&book, design, temp.as_file().try_clone().map_err(disk)?)?;
    } else {
        let mut out = BufWriter::new(temp.as_file_mut());
        match edition.format {
            Output::Docx | Output::Epub => {
                let mut zip = ZipWriter::new(out);
                if edition.format == Output::Docx {
                    docx::write(&book, &mut zip)?;
                } else {
                    epub::write(&book, &mut zip, design.cover.as_deref())?;
                }
                out = zip.finish().map_err(disk)?;
            }
            format => book.text(&mut out, format)?,
        }
        out.flush().map_err(disk)?;
    }
    sqlite::publish(temp, path)
}
