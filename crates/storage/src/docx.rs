//! Read selected Open XML parts in memory. Never extract paths, execute
//! macros, follow relationships or contact an external resource.
mod styles;
use super::{disk, library, sqlite};
use lunita_application::{Failure, ImportOrigin, ImportReport, Result};
use lunita_domain::{Document, Id, Kind, Project, Span, Style};
use roxmltree::{Node as Xml, ParsingOptions};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{BufReader, Read},
    path::Path,
};
use styles::{Role, Styles};
use zip::ZipArchive;

const MIB: u64 = 1024 * 1024;
const WORD: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const STRICT: &str = "http://purl.oclc.org/ooxml/wordprocessingml/main";
type Package = ZipArchive<BufReader<File>>;

fn invalid() -> Failure {
    Failure::Message(
        "No se pudo leer el DOCX. Comprueba que esté completo y sin contraseña.".into(),
    )
}

fn limit() -> Failure {
    Failure::Message(
        "El DOCX supera los límites de importación. Divide el manuscrito en partes más pequeñas."
            .into(),
    )
}

fn read_part(zip: &mut Package, name: &str, max: u64) -> Result<String> {
    let part = zip.by_name(name).map_err(|_| invalid())?;
    if part.size() > max {
        return Err(limit());
    }
    let mut xml = String::new();
    part.take(max + 1)
        .read_to_string(&mut xml)
        .map_err(|_| invalid())?;
    if xml.len() as u64 > max {
        return Err(limit());
    }
    Ok(xml)
}

fn parse(value: &str, nodes: u32) -> Result<roxmltree::Document<'_>> {
    roxmltree::Document::parse_with_options(
        value,
        ParsingOptions {
            nodes_limit: nodes,
            allow_dtd: false,
            entity_resolver: None,
        },
    )
    .map_err(|_| invalid())
}
fn is(n: Xml<'_, '_>, name: &str) -> bool {
    n.is_element()
        && n.tag_name().name() == name
        && matches!(n.tag_name().namespace(), Some(WORD | STRICT))
}
fn attr<'a>(n: Xml<'a, '_>, name: &str) -> Option<&'a str> {
    n.attribute((WORD, name))
        .or_else(|| n.attribute((STRICT, name)))
}
fn child<'a, 's>(n: Xml<'a, 's>, name: &str) -> Option<Xml<'a, 's>> {
    n.children().find(|c| is(*c, name))
}
fn val<'a>(n: Xml<'a, '_>, name: &str) -> Option<&'a str> {
    attr(child(n, name)?, "val")
}

#[derive(Default)]
struct Prose {
    text: String,
    chars: usize,
    spans: Vec<Span>,
    paragraphs: usize,
}
impl Prose {
    fn push(&mut self, text: &str, style: Style) {
        let start = self.chars;
        self.text.push_str(text);
        self.chars += text.chars().count();
        if style != Style::default() && start < self.chars {
            self.spans.push(Span::new(start..self.chars, style));
        }
    }
    fn append(&mut self, p: Self) {
        if self.paragraphs > 0 {
            self.push("\n", Style::default());
        }
        self.paragraphs += 1;
        let offset = self.chars;
        self.text.push_str(&p.text);
        self.chars += p.chars;
        self.spans.extend(p.spans.into_iter().map(|s| {
            let range = s.range();
            Span::new(offset + range.start..offset + range.end, s.style())
        }));
    }
    fn finish(self) -> Result<Document> {
        Document::from_parts(&self.text, self.spans).map_err(|_| invalid())
    }
}

struct Block {
    title: String,
    depth: usize,
    part: bool,
    prose: Prose,
}

struct Reader {
    styles: Styles,
    title: String,
    subtitle: Option<String>,
    preface: Prose,
    blocks: Vec<Block>,
    report: ImportReport,
}

impl Reader {
    fn inlines(
        &mut self,
        parent: Xml<'_, '_>,
        p: &mut Prose,
        style: Style,
        depth: usize,
    ) -> Result<()> {
        if depth > 64 {
            return Err(limit());
        }
        for n in parent.children().filter(|n| n.is_element()) {
            if !matches!(n.tag_name().namespace(), Some(WORD | STRICT)) {
                if n.tag_name().name() == "AlternateContent" {
                    self.report.external_resources += 1;
                }
                continue;
            }
            match n.tag_name().name() {
                "r" => self.inlines(n, p, self.styles.run(n, style), depth + 1)?,
                "ins" | "moveTo" | "hyperlink" | "smartTag" | "sdt" | "sdtContent"
                | "fldSimple" | "customXml" => self.inlines(n, p, style, depth + 1)?,
                "t" => p.push(n.text().unwrap_or_default(), style),
                "tab" | "ptab" => p.push("\t", style),
                "br" | "cr" => p.push("\n", style),
                "noBreakHyphen" => p.push("‑", style),
                "softHyphen" => p.push("\u{ad}", style),
                "drawing" | "object" | "pict" | "footnoteReference" | "endnoteReference"
                | "commentReference" | "sym" => self.report.external_resources += 1,
                // Field instructions, removed text and revision metadata are not visible prose.
                _ => (),
            }
        }
        Ok(())
    }

    fn paragraph(&mut self, node: Xml<'_, '_>, in_table: bool) -> Result<()> {
        let (role, style) = self.styles.paragraph(node);
        let mut p = Prose::default();
        self.inlines(node, &mut p, style, 0)?;
        let name = p.text.trim();
        let at_start = self.preface.paragraphs == 0 && self.blocks.is_empty();
        match if in_table { Role::Body } else { role } {
            Role::Title if at_start && self.title.is_empty() && !name.is_empty() => {
                self.title = name.into();
            }
            Role::Subtitle
                if at_start
                    && !self.title.is_empty()
                    && self.subtitle.is_none()
                    && !name.is_empty() =>
            {
                self.subtitle = Some(name.to_string());
            }
            Role::Heading { depth, part } if !name.is_empty() => {
                if self.blocks.len() >= 20_000 {
                    return Err(limit());
                }
                self.blocks.push(Block {
                    title: name.to_string(),
                    depth,
                    part,
                    prose: Prose::default(),
                });
            }
            _ => self
                .blocks
                .last_mut()
                .map_or(&mut self.preface, |b| &mut b.prose)
                .append(p),
        }
        Ok(())
    }

    fn walk(&mut self, root: Xml<'_, '_>, depth: usize, table: bool) -> Result<()> {
        if depth > 64 {
            return Err(limit());
        }
        for n in root.children().filter(|n| n.is_element()) {
            if !matches!(n.tag_name().namespace(), Some(WORD | STRICT)) {
                continue;
            }
            match n.tag_name().name() {
                "p" => self.paragraph(n, table)?,
                "tbl" | "tr" | "tc" => self.walk(n, depth + 1, true)?,
                "sdt" | "sdtContent" | "customXml" | "ins" | "moveTo" => {
                    self.walk(n, depth + 1, table)?
                }
                "altChunk" => self.report.external_resources += 1,
                _ => (),
            }
        }
        Ok(())
    }
    fn finish(mut self, fallback: &str, destination: &Path) -> Result<ImportReport> {
        let title = if self.title.is_empty() {
            fallback
        } else {
            &self.title
        };
        let mut project = Project::new(title)?;
        if let Some(subtitle) = self.subtitle {
            project.details_mut(Id::MANUSCRIPT)?.notes = subtitle;
        }
        let mut bodies = BTreeMap::new();
        let mut active = None;
        if self.blocks.is_empty() && self.preface.text.trim().is_empty() {
            return Err(Failure::Message(
                "No se encontró texto en el cuerpo del DOCX. El original se conserva.".into(),
            ));
        }
        if self.blocks.is_empty() || !self.preface.text.trim().is_empty() {
            let id = project.add(Id::MANUSCRIPT, Kind::Text, title)?;
            active = Some(id);
            self.report.nonempty += 1;
            bodies.insert(id, self.preface.finish()?);
        }
        let mut parents = vec![(0, Id::MANUSCRIPT)];
        let mut blocks = self.blocks.into_iter().peekable();
        while let Some(block) = blocks.next() {
            while parents
                .last()
                .is_some_and(|&(level, _)| level >= block.depth)
            {
                parents.pop();
            }
            let part = block.part || blocks.peek().is_some_and(|next| next.depth > block.depth);
            let kind = if part { Kind::Folder } else { Kind::Text };
            let parent = parents.last().ok_or_else(invalid)?.1;
            let id = project.add(parent, kind, &block.title)?;
            if part {
                parents.push((block.depth, id));
            }
            let doc = block.prose.finish()?;
            if doc.is_empty() {
                if !part {
                    self.report.empty += 1;
                }
            } else {
                self.report.nonempty += 1;
                active.get_or_insert(id);
            }
            bodies.insert(id, doc);
        }
        let active = active
            .or_else(|| bodies.keys().next().copied())
            .ok_or_else(invalid)?;
        let batch = library::initial(project, active, bodies)?;
        sqlite::create(destination, &batch)?;
        Ok(self.report)
    }
}

pub(crate) fn import(source: &Path, destination: &Path) -> Result<ImportReport> {
    let file = File::open(source).map_err(disk)?;
    if file.metadata().map_err(disk)?.len() > 512 * MIB {
        return Err(limit());
    }
    let mut zip = ZipArchive::new(BufReader::new(file)).map_err(|_| invalid())?;
    if zip.len() > 16_384 {
        return Err(limit());
    }
    let styles = if zip.index_for_name("word/styles.xml").is_some() {
        Styles::read(&read_part(&mut zip, "word/styles.xml", 4 * MIB)?)?
    } else {
        Styles::default()
    };
    let mut reader = Reader {
        styles,
        title: String::new(),
        subtitle: None,
        preface: Prose::default(),
        blocks: Vec::new(),
        report: ImportReport {
            origin: ImportOrigin::Docx,
            ..Default::default()
        },
    };
    {
        let text = read_part(&mut zip, "word/document.xml", 64 * MIB)?;
        let xml = parse(&text, 1_500_000)?;
        let root = xml.root_element();
        if !is(root, "document") {
            return Err(invalid());
        }
        reader.walk(child(root, "body").ok_or_else(invalid)?, 0, false)?;
    }
    let fallback = source
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Manuscrito");
    reader.finish(fallback, destination)
}
