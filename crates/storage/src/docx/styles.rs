use super::{Xml, attr, child, invalid, is, parse, val};
use lunita_application::Result;
use lunita_domain::{Mark, Style};
use std::collections::HashMap;

#[derive(Clone, Copy, Default, Debug)]
pub(super) enum Role {
    #[default]
    Body,
    Title,
    Subtitle,
    Heading {
        depth: usize,
        part: bool,
    },
    Break,
}

fn level(value: &str) -> Option<usize> {
    value
        .trim()
        .parse::<usize>()
        .ok()
        .filter(|n| (1..=9).contains(n))
}

fn named(id: &str) -> Option<Role> {
    let key = id.to_lowercase().replace([' ', '-'], "");
    match key.as_str() {
        "title" | "título" | "ttulo" | "titulo" => Some(Role::Title),
        "subtitle" | "subtítulo" | "subttulo" | "subtitulo" => Some(Role::Subtitle),
        "lunitabreak" => Some(Role::Break),
        _ => {
            for prefix in [
                "heading",
                "título",
                "ttulo",
                "titulo",
                "encabezado",
                "lunitapart",
            ] {
                if let Some(depth) = key.strip_prefix(prefix).and_then(level) {
                    return Some(Role::Heading {
                        depth,
                        part: prefix == "lunitapart",
                    });
                }
            }
            None
        }
    }
}

fn outline(p: Xml<'_, '_>) -> Option<Role> {
    let n = val(p, "outlineLvl")?.parse::<usize>().ok()?;
    (n < 9).then_some(Role::Heading {
        depth: n.saturating_add(1),
        part: false,
    })
}

// A missing attribute inherits. An explicit <w:b w:val="0"/> cancels bold.
#[derive(Default, Debug, Clone, Copy)]
struct Format {
    on: u8,
    off: u8,
}

impl Format {
    fn read(run: Xml<'_, '_>) -> Self {
        let mut f = Self::default();
        for item in run.children().filter(|n| n.is_element()) {
            let mark = match item.tag_name().name() {
                "b" => Mark::Bold,
                "i" => Mark::Italic,
                "u" => Mark::Underline,
                "strike" | "dstrike" => Mark::Strike,
                "highlight" => Mark::Highlight,
                _ => continue,
            };
            if matches!(attr(item, "val"), Some("none" | "0" | "false" | "off")) {
                f.off |= mark as u8;
            } else {
                f.on |= mark as u8;
            }
        }
        f
    }

    fn apply(self, base: Style) -> Style {
        Style::from_bits((base.bits() | self.on) & !self.off).expect("supported Word styles")
    }
}

struct Definition {
    base: Option<String>,
    role: Option<Role>,
    format: Format,
}

#[derive(Default)]
pub(super) struct Styles(HashMap<String, Definition>);
impl Styles {
    pub(super) fn read(text: &str) -> Result<Self> {
        let xml = parse(text, 120_000)?;
        let mut rules = HashMap::new();
        for style in xml.root_element().children().filter(|n| is(*n, "style")) {
            let Some(id) = attr(style, "styleId") else {
                continue;
            };
            let role = named(id)
                .or_else(|| child(style, "pPr").and_then(outline))
                .or_else(|| val(style, "name").and_then(named));
            let def = Definition {
                base: val(style, "basedOn").map(str::to_owned),
                role,
                format: child(style, "rPr").map(Format::read).unwrap_or_default(),
            };
            if rules.insert(id.to_string(), def).is_some() {
                return Err(invalid());
            }
        }
        Ok(Self(rules))
    }

    fn resolve(&self, id: &str, base: Style, depth: u8) -> (Role, Style) {
        if depth >= 16 {
            return (Role::Body, base);
        }
        let Some(def) = self.0.get(id) else {
            return (named(id).unwrap_or_default(), base);
        };
        let (parent, inherited) = def
            .base
            .as_deref()
            .map(|s| self.resolve(s, base, depth + 1))
            .unwrap_or((Role::Body, base));
        (def.role.unwrap_or(parent), def.format.apply(inherited))
    }

    pub(super) fn paragraph(&self, node: Xml<'_, '_>) -> (Role, Style) {
        let Some(p) = child(node, "pPr") else {
            return Default::default();
        };
        let (kind, style) = val(p, "pStyle")
            .map(|id| self.resolve(id, Style::default(), 0))
            .unwrap_or_default();
        if let Role::Heading { part: true, .. } = kind {
            (kind, style)
        } else {
            (outline(p).unwrap_or(kind), style)
        }
    }

    pub(super) fn run(&self, node: Xml<'_, '_>, base: Style) -> Style {
        let Some(props) = child(node, "rPr") else {
            return base;
        };
        let style = val(props, "rStyle").map_or(base, |id| self.resolve(id, base, 0).1);
        Format::read(props).apply(style)
    }
}
