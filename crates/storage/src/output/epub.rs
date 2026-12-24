//! EPUB 3.3 with a reflowable spine and a hierarchical, visible table of contents.
use super::*;

const CONTAINER: &str = r#"<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="EPUB/book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#;
const CSS: &str = "body{font-family:serif;line-height:1.55;margin:5%}h1,h2{text-align:center;font-weight:normal;line-height:1.2;margin:2em 0 1.4em}p{margin:0;white-space:pre-wrap;orphans:2;widows:2}p+p{text-indent:1.4em}.title{text-align:center;margin:20% 0 12%}ol{list-style:none;padding-left:1.2em}li{margin:.6em 0}a{color:inherit;text-decoration:none}mark{color:#382909;background:#ffe5a3}";
const END: &str = "</body></html>";

fn page(out: &mut Archive<'_>, path: &str, title: &str) -> Result<()> {
    entry(out, &format!("EPUB/{path}.xhtml"), "")?;
    write!(out, r#"{XML}<!DOCTYPE html><html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" xml:lang="es" lang="es"><head><meta charset="utf-8"/><title>{}</title><link rel="stylesheet" type="text/css" href="book.css"/></head><body>"#, escape(title)).map_err(disk)
}

// Work titles hidden by the author must also stay out of the file's
// navigation metadata, filenames and chapter <title> elements.
fn label<'a>(section: &Section<'a>, ordinal: usize) -> Cow<'a, str> {
    match section.heading {
        Some(heading) => Cow::Borrowed(heading),
        None => Cow::Owned(format!("Sección {}", ordinal + 1)),
    }
}

fn navigation(book: &Book<'_>, out: &mut Archive<'_>) -> Result<()> {
    page(out, "contents", "Índice")?;
    write!(
        out,
        r#"<nav epub:type="toc" id="toc"><h1>Índice</h1><ol><li><a href="title.xhtml">{}</a></li>"#,
        escape(book.title)
    )
    .map_err(disk)?;
    let mut depth = 1;
    for (index, section) in book.sections.iter().enumerate() {
        if section.depth > depth {
            debug_assert_eq!(section.depth, depth + 1);
            write!(out, "<ol>").map_err(disk)?;
            depth += 1;
        } else if index > 0 {
            write!(out, "</li>").map_err(disk)?;
            while depth > section.depth {
                write!(out, "</ol></li>").map_err(disk)?;
                depth -= 1;
            }
        }
        write!(
            out,
            r#"<li><a href="s{index}.xhtml">{}</a>"#,
            escape(&label(section, index))
        )
        .map_err(disk)?;
    }
    for _ in 0..depth {
        write!(out, "</li></ol>").map_err(disk)?;
    }
    write!(out, "</nav>{END}").map_err(disk)
}

fn package(book: &Book<'_>, out: &mut Archive<'_>, cover: bool, media: &Media) -> Result<()> {
    entry(out, "EPUB/book.opf", "")?;
    let uid = uuid::Uuid::new_v4();
    let now = jiff::Timestamp::now()
        .strftime("%Y-%m-%dT%H:%M:%SZ")
        .to_string();
    write!(out, r#"{XML}<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid" xml:lang="es">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:identifier id="uid">urn:uuid:{uid}</dc:identifier><dc:title>{}</dc:title><dc:language>es</dc:language>
<meta property="dcterms:modified">{now}</meta>"#, escape(book.title)).map_err(disk)?;
    if !book.author.is_empty() {
        write!(out, "<dc:creator>{}</dc:creator>", escape(book.author)).map_err(disk)?;
    }
    write!(
        out,
        r#"</metadata><manifest>
<item id="title" href="title.xhtml" media-type="application/xhtml+xml"/>
<item id="nav" href="contents.xhtml" media-type="application/xhtml+xml" properties="nav"/>
<item id="css" href="book.css" media-type="text/css"/>"#
    )
    .map_err(disk)?;
    if cover {
        write!(
            out,
            r#"<item id="art" href="cover.jpg" media-type="image/jpeg" properties="cover-image"/>
<item id="cover" href="cover.xhtml" media-type="application/xhtml+xml"/>"#
        )
        .map_err(disk)?;
    }
    for (id, format) in media.0.values() {
        write!(
            out,
            r#"<item id="figure{id}" href="figure{id}.{}" media-type="{}"/>"#,
            format.extension(),
            format.mime()
        )
        .map_err(disk)?;
    }
    for i in 0..book.sections.len() {
        write!(
            out,
            r#"<item id="s{i}" href="s{i}.xhtml" media-type="application/xhtml+xml"/>"#
        )
        .map_err(disk)?;
    }
    write!(
        out,
        r#"</manifest><spine>{}<itemref idref="title"/><itemref idref="nav"/>"#,
        if cover {
            r#"<itemref idref="cover"/>"#
        } else {
            ""
        }
    )
    .map_err(disk)?;
    for i in 0..book.sections.len() {
        write!(out, r#"<itemref idref="s{i}"/>"#).map_err(disk)?;
    }
    write!(out, "</spine></package>").map_err(disk)
}

pub(super) fn write(book: &Book<'_>, out: &mut Archive<'_>, cover: Option<&[u8]>) -> Result<()> {
    // OCF requires this exact member first, stored without compression or a BOM.
    entry(out, "mimetype", "application/epub+zip")?;
    entry(out, "META-INF/container.xml", CONTAINER)?;
    entry(out, "EPUB/book.css", CSS)?;
    let mut media = Media::default();
    if let Some(bytes) = cover {
        out.start_file(
            "EPUB/cover.jpg",
            SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
        )
        .map_err(disk)?;
        out.write_all(bytes).map_err(disk)?;
        page(out, "cover", "Portada")?;
        write!(out, r#"<section epub:type="cover"><img style="display:block;margin:auto;max-width:100%;max-height:90vh" src="cover.jpg" alt="Portada"/></section>{END}"#).map_err(disk)?;
    }
    page(out, "title", book.title)?;
    write!(
        out,
        r#"<section epub:type="titlepage" class="title"><h1>{}</h1>"#,
        escape(book.title)
    )
    .map_err(disk)?;
    if !book.author.is_empty() {
        write!(out, "<p>{}</p>", escape(book.author)).map_err(disk)?;
    }
    write!(out, "</section>{END}").map_err(disk)?;
    navigation(book, out)?;
    for (i, section) in book.sections.iter().enumerate() {
        page(out, &format!("s{i}"), &label(section, i))?;
        if let Some(title) = section.heading {
            write!(out, "<h1>{}</h1>", escape(title)).map_err(disk)?;
        }
        let body = sqlite::read_body(book.db, section.node.id)?;
        if !body.is_empty() {
            write!(out, "<p>").map_err(disk)?;
            let mut empty = true;
            fragments(&body, |fragment| match fragment {
                Fragment::Break => {
                    if empty {
                        write!(out, "<br/>")?;
                    }
                    empty = true;
                    write!(out, "</p><p>")
                }
                Fragment::Picture(image) => {
                    empty = false;
                    write!(
                        out,
                        r#"<img style="{}" alt="Ilustración" src="figure{}.{}"/>"#,
                        picture_css(image),
                        media.id(image),
                        image.format.extension()
                    )
                }
                Fragment::Text(text, style) => {
                    empty = false;
                    write!(out, "{}", rich(text, style, Output::Epub))
                }
            })
            .map_err(disk)?;
            if empty {
                write!(out, "<br/>").map_err(disk)?;
            }
            write!(out, "</p>").map_err(disk)?;
        }
        write!(out, "{END}").map_err(disk)?;
    }
    package(book, out, cover.is_some(), &media)?;
    media.write(book.db, out, "EPUB")
}
