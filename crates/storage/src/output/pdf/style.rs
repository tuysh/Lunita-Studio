//! A deliberately small, closed language. No URLs, file imports, arbitrary
//! Pango attributes or active HTML can come from an untrusted project.
use super::*;
use std::collections::BTreeMap;

#[derive(Clone)]
pub(super) struct Style {
    pub family: String,
    pub size: f64,
    pub leading: f64,
    pub gap: f64,
    pub indent: f64,
    pub align: pango::Alignment,
    pub justify: bool,
    pub color: u32,
    pub bold: bool,
    pub italic: bool,
}

fn invalid(rule: &str) -> Failure {
    Failure::Message(format!(
        "Revisa el CSS del PDF. Regla no admitida «{}».",
        rule.chars().take(60).collect::<String>()
    ))
}

fn number(s: &str, unit: &str, min: f64, max: f64) -> Result<f64> {
    s.strip_suffix(unit)
        .and_then(|n| n.parse().ok())
        .filter(|n| (min..=max).contains(n))
        .ok_or_else(|| invalid(s))
}

impl Style {
    fn apply(&mut self, rule: &str) -> Result<()> {
        let (name, value) = rule.split_once(':').ok_or_else(|| invalid(rule))?;
        let value = value.trim();
        match name.trim() {
            "font-family" => {
                let name = value.trim_matches(['"', '\'']);
                if name.is_empty()
                    || name.len() > 100
                    || name.chars().any(char::is_control)
                    || name.contains(['(', ')'])
                {
                    return Err(invalid(rule));
                }
                self.family = name.into();
            }
            "font-size" => self.size = number(value, "pt", 6., 42.)?,
            "line-height" => self.leading = number(value, "", 1., 3.)?,
            "margin-bottom" => self.gap = number(value, "pt", 0., 72.)?,
            "text-indent" => self.indent = number(value, "pt", 0., 60.)?,
            "font-weight" if matches!(value, "bold" | "normal") => self.bold = value == "bold",
            "font-style" if matches!(value, "italic" | "normal") => self.italic = value == "italic",
            "text-align" => {
                self.justify = value == "justify";
                self.align = match value {
                    "center" => pango::Alignment::Center,
                    "left" | "justify" => pango::Alignment::Left,
                    "right" => pango::Alignment::Right,
                    _ => return Err(invalid(rule)),
                };
            }
            "color" if value.len() == 7 && value.starts_with('#') => {
                self.color = u32::from_str_radix(&value[1..], 16).map_err(|_| invalid(rule))?;
            }
            _ => return Err(invalid(rule)),
        }
        Ok(())
    }
}

pub(super) fn styles(pages: &Pages) -> Result<BTreeMap<&'static str, Style>> {
    if pages.family.len() > 100 || pages.family.chars().any(char::is_control) {
        return Err(invalid("font-family"));
    }
    let size = f64::from(pages.points.clamp(8, 24));
    let body = Style {
        family: pages.family.clone(),
        size,
        leading: f64::from(pages.leading_percent.clamp(100, 250)) / 100.,
        gap: pages.paragraph_gap.min(40).into(),
        indent: if pages.indent { size * 1.25 } else { 0. },
        align: pango::Alignment::Left,
        justify: pages.justify,
        color: 0x211e1b,
        bold: false,
        italic: false,
    };
    let centered = Style {
        align: pango::Alignment::Center,
        justify: false,
        indent: 0.,
        gap: 12.,
        leading: 1.25,
        ..body.clone()
    };
    let running = Style {
        size: 9.,
        color: 0x655f59,
        ..centered.clone()
    };
    let mut sheet = BTreeMap::from([
        (
            "h1",
            Style {
                size: size * 2.,
                bold: true,
                ..centered.clone()
            },
        ),
        (
            "h2",
            Style {
                size: size * 1.4,
                ..centered.clone()
            },
        ),
        (
            ".autor",
            Style {
                italic: true,
                ..centered.clone()
            },
        ),
        (".intro", centered),
        ("header", running.clone()),
        ("footer", running),
        ("p", body),
    ]);
    let mut css = pages.css.trim();
    while !css.is_empty() {
        let (selector, rest) = css.split_once('{').ok_or_else(|| invalid(css))?;
        let (rules, rest) = rest.split_once('}').ok_or_else(|| invalid(rest))?;
        let style = sheet
            .get_mut(selector.trim())
            .ok_or_else(|| invalid(selector))?;
        for rule in rules.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            style.apply(rule)?;
        }
        css = rest.trim();
    }
    for key in ["header", "footer"] {
        if sheet[key].size > 14. {
            return Err(invalid("Máximo de 14pt en cabecera y pie"));
        }
    }
    Ok(sheet)
}

fn bad_html() -> Failure {
    Failure::Message("Revisa el HTML inicial. Usa párrafos <p> con <em>, <strong>, <u>, <s> o <br/>, sin atributos.".into())
}

pub(super) fn intro(source: &str) -> Result<Vec<String>> {
    let xml = format!("<root>{source}</root>");
    let doc = roxmltree::Document::parse(&xml).map_err(|_| bad_html())?;
    let mut result = Vec::new();
    for block in doc.root_element().children() {
        if block.is_text() && block.text().unwrap_or_default().trim().is_empty() {
            continue;
        }
        if !block.has_tag_name("p") || block.attributes().len() != 0 {
            return Err(bad_html());
        }
        let mut text = String::new();
        inline(block, &mut text, 0)?;
        result.push(text);
    }
    Ok(result)
}

fn inline(parent: roxmltree::Node<'_, '_>, text: &mut String, depth: usize) -> Result<()> {
    if depth > 16 {
        return Err(bad_html());
    }
    for node in parent.children() {
        if node.is_text() {
            text.push_str(&escape(node.text().unwrap_or_default()));
            continue;
        }
        if !node.is_element() || node.attributes().len() != 0 {
            return Err(bad_html());
        }
        let tag = match node.tag_name().name() {
            "em" => "i",
            "strong" => "b",
            "u" => "u",
            "s" => "s",
            "br" if !node.has_children() => {
                text.push('\n');
                continue;
            }
            _ => return Err(bad_html()),
        };
        text.push_str(&format!("<{tag}>"));
        inline(node, text, depth + 1)?;
        text.push_str(&format!("</{tag}>"));
    }
    Ok(())
}
