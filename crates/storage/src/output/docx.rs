//! A minimal WordprocessingML package with outline levels that work in
//! Word's navigation pane. Named part styles preserve empty folders on import.
use super::*;

const NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const TYPES: &str = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="png" ContentType="image/png"/>
<Default Extension="jpg" ContentType="image/jpeg"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
<Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#;
const RELS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#;
const CONTENT_RELS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#;

fn styles(out: &mut impl Write) -> io::Result<()> {
    write!(
        out,
        r#"{XML}<w:styles xmlns:w="{NS}">
<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/>
<w:pPr><w:widowControl/><w:spacing w:after="0" w:line="360" w:lineRule="auto"/><w:ind w:firstLine="360"/></w:pPr>
<w:rPr><w:rFonts w:ascii="Georgia" w:hAnsi="Georgia"/><w:sz w:val="24"/><w:lang w:val="es-ES"/></w:rPr></w:style>"#
    )?;
    for (id, size) in [("Title", 44), ("Subtitle", 28), ("LunitaBreak", 24)] {
        write!(
            out,
            r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{id}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/>
<w:pPr><w:keepNext/><w:spacing w:before="240" w:after="240"/><w:ind w:firstLine="0"/><w:jc w:val="center"/></w:pPr><w:rPr><w:sz w:val="{size}"/></w:rPr></w:style>"#
        )?;
    }
    for level in 1..=9 {
        let outline = level - 1;
        let size = if level == 1 { 34 } else { 28 };
        write!(
            out,
            r#"<w:style w:type="paragraph" w:styleId="Heading{level}"><w:name w:val="heading {level}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/>
<w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="400" w:after="180"/><w:ind w:firstLine="0"/><w:outlineLvl w:val="{outline}"/></w:pPr>
<w:rPr><w:b/><w:sz w:val="{size}"/></w:rPr></w:style>
<w:style w:type="paragraph" w:customStyle="1" w:styleId="LunitaPart{level}"><w:name w:val="Parte {level}"/><w:basedOn w:val="Heading{level}"/><w:next w:val="Normal"/><w:qFormat/></w:style>"#
        )?;
    }
    write!(out, "</w:styles>")
}

fn heading(out: &mut impl Write, style: &str, value: &str) -> io::Result<()> {
    write!(
        out,
        r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr><w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        escape(value)
    )
}

fn run(out: &mut impl Write, text: &str, style: Style) -> io::Result<()> {
    write!(out, "<w:r>")?;
    if style != Style::default() {
        write!(out, "<w:rPr>")?;
        for (mark, tag) in [
            (Mark::Bold, "<w:b/>"),
            (Mark::Italic, "<w:i/>"),
            (Mark::Strike, "<w:strike/>"),
            (Mark::Highlight, r#"<w:highlight w:val="yellow"/>"#),
            (Mark::Underline, r#"<w:u w:val="single"/>"#),
        ] {
            if style.has(mark) {
                write!(out, "{tag}")?;
            }
        }
        write!(out, "</w:rPr>")?;
    }
    for (index, chunk) in text.split('\t').enumerate() {
        if index > 0 {
            write!(out, "<w:tab/>")?;
        }
        if !chunk.is_empty() {
            write!(out, r#"<w:t xml:space="preserve">{}</w:t>"#, escape(chunk))?;
        }
    }
    write!(out, "</w:r>")
}

fn write_picture(
    out: &mut impl Write,
    picture: &Illustration,
    figure: usize,
    id: usize,
) -> io::Result<()> {
    let alignment = match picture.layout.alignment {
        PictureAlignment::Left => "left",
        PictureAlignment::Center => "center",
        PictureAlignment::Right => "right",
    };
    write!(
        out,
        r#"<w:pPr><w:spacing w:line="240" w:lineRule="auto"/><w:ind w:firstLine="0"/><w:jc w:val="{alignment}"/></w:pPr>"#
    )?;
    // 635 EMUs per twip. Reserve space for the inline baseline.
    let (w, h) = picture.fitted_size((11906. - 2880.) * 635., 8400000., 9525.);
    let (x, y) = (w.round().max(1.) as u64, h.round().max(1.) as u64);
    write!(
        out,
        r#"<w:r><w:drawing><wp:inline>
<wp:extent cx="{x}" cy="{y}"/><wp:docPr id="{figure}" name="Ilustración {figure}"/>
<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">
<pic:pic><pic:nvPicPr><pic:cNvPr id="{figure}" name="Ilustración {figure}"/><pic:cNvPicPr/></pic:nvPicPr>
<pic:blipFill><a:blip r:embed="figure{id}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>
<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{x}" cy="{y}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>
</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
    )
}

pub(super) fn write(book: &Book<'_>, out: &mut Archive<'_>) -> Result<()> {
    entry(out, "[Content_Types].xml", TYPES)?;
    entry(out, "_rels/.rels", RELS)?;
    let mut media = Media::default();
    let mut figure = 0;
    entry(
        out,
        "docProps/core.xml",
        &format!(
            r#"{XML}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title><dc:creator>{}</dc:creator></cp:coreProperties>"#,
            escape(book.title),
            escape(book.author)
        ),
    )?;
    entry(out, "word/styles.xml", "")?;
    styles(out).map_err(disk)?;
    entry(out, "word/document.xml", "")?;
    write!(out, r#"{XML}<w:document xmlns:w="{NS}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><w:body>"#).map_err(disk)?;
    heading(out, "Title", book.title).map_err(disk)?;
    if !book.author.is_empty() {
        heading(out, "Subtitle", book.author).map_err(disk)?;
    }
    for section in &book.sections {
        if let Some(title) = section.heading {
            let kind = if section.node.is_folder() {
                "LunitaPart"
            } else {
                "Heading"
            };
            heading(out, &format!("{kind}{}", section.depth.min(9)), title).map_err(disk)?;
        } else if section.separator {
            heading(out, "LunitaBreak", "* * *").map_err(disk)?;
        }
        let doc = sqlite::read_body(book.db, section.node.id)?;
        if doc.is_empty() {
            continue;
        }
        write!(out, "<w:p>").map_err(disk)?;
        // Word requires paragraph properties before the first run. Keep
        // figures separate even if adjacent newlines were removed.
        enum Paragraph {
            Empty,
            Text,
            Picture,
        }
        let mut paragraph = Paragraph::Empty;
        fragments(&doc, |f| match f {
            Fragment::Break => {
                paragraph = Paragraph::Empty;
                write!(out, "</w:p><w:p>")
            }
            Fragment::Text(text, style) => {
                if matches!(paragraph, Paragraph::Picture) {
                    write!(out, "</w:p><w:p>")?;
                }
                paragraph = Paragraph::Text;
                run(out, text, style)
            }
            Fragment::Picture(picture) => {
                if !matches!(paragraph, Paragraph::Empty) {
                    write!(out, "</w:p><w:p>")?;
                }
                paragraph = Paragraph::Picture;
                figure += 1;
                write_picture(out, picture, figure, media.id(picture))
            }
        })
        .map_err(disk)?;
        write!(out, "</w:p>").map_err(disk)?;
    }
    write!(out, r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"#).map_err(disk)?;
    entry(out, "word/_rels/document.xml.rels", CONTENT_RELS)?;
    for (id, format) in media.0.values() {
        write!(out,r#"<Relationship Id="figure{id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/figure{id}.{}"/>"#,format.extension()).map_err(disk)?;
    }
    write!(out, "</Relationships>").map_err(disk)?;
    media.write(book.db, out, "word/media")
}
