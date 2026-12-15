//! Read the text subset of RTF used by the project importer.
//! Ignore destinations rather than interpreting fields, objects, or links.
//! Input offsets are bytes, \u values are UTF-16 units and spans are scalars.
use encoding_rs::{Encoding, MACINTOSH, UTF_8, WINDOWS_1252};
use lunita_application::{Failure, Result};
use lunita_domain::{Document, Mark, Span, Style};

#[derive(Clone, Copy)]
struct Group {
    style: Style,
    encoding: &'static Encoding,
    fallback: u8,
    skip: bool,
    hidden: bool,
}

impl Default for Group {
    fn default() -> Self {
        Self {
            style: Style::default(),
            encoding: WINDOWS_1252,
            fallback: 1,
            skip: false,
            hidden: false,
        }
    }
}

#[derive(Default)]
struct Prose {
    text: String,
    characters: usize,
    spans: Vec<Span>,
    styled_from: usize,
    active: Style,
    high: Option<u16>,
}

impl Prose {
    fn style(&mut self, next: Style) {
        if self.active == next {
            return;
        }
        if self.active != Style::default() && self.styled_from < self.characters {
            self.spans
                .push(Span::new(self.styled_from..self.characters, self.active));
        }
        self.styled_from = self.characters;
        self.active = next;
    }

    fn push(&mut self, c: char, group: Group) {
        if !group.skip && !group.hidden {
            self.style(group.style);
            self.text.push(c);
            self.characters += 1;
        }
    }

    fn unicode(&mut self, n: u16, group: Group) -> Result<()> {
        if group.skip || group.hidden {
            return Ok(());
        }
        if let Some(high) = self.high.take() {
            if !(0xdc00..=0xdfff).contains(&n) {
                return Err(Failure::Corrupt);
            }
            let codepoint = 0x10000 + ((high as u32 - 0xd800) << 10) + (n as u32 - 0xdc00);
            self.push(char::from_u32(codepoint).ok_or(Failure::Corrupt)?, group);
        } else if (0xd800..=0xdbff).contains(&n) {
            self.high = Some(n);
        } else {
            self.push(char::from_u32(n as u32).ok_or(Failure::Corrupt)?, group);
        }
        Ok(())
    }

    fn flush(&mut self, bytes: &mut Vec<u8>, group: Group) -> Result<()> {
        if bytes.is_empty() {
            return Ok(());
        }
        let text = group
            .encoding
            .decode_without_bom_handling_and_without_replacement(bytes)
            .ok_or_else(|| {
                Failure::Message(
                    "El archivo RTF contiene texto que no se puede decodificar.".into(),
                )
            })?;
        if self.high.is_some() {
            return Err(Failure::Corrupt);
        }
        self.style(group.style);
        self.text.push_str(&text);
        self.characters += text.chars().count();
        bytes.clear();
        Ok(())
    }

    fn finish(mut self) -> Result<Document> {
        if self.high.is_some() {
            return Err(Failure::Corrupt);
        }
        self.style(Style::default());
        if self.text.ends_with('\n') {
            self.text.pop();
            self.characters -= 1;
            if let Some(last) = self.spans.pop_if(|s| s.range().end > self.characters)
                && last.range().start < self.characters
            {
                self.spans
                    .push(Span::new(last.range().start..self.characters, last.style()));
            }
        }
        Document::from_parts(&self.text, self.spans).map_err(|_| Failure::Corrupt)
    }
}

struct Reader<'a> {
    input: &'a [u8],
    group: Group,
    bytes: Vec<u8>,
    skip_bytes: u8,
    prose: Prose,
}

impl Reader<'_> {
    fn take(&mut self, len: usize) -> Result<&[u8]> {
        let (data, rest) = self.input.split_at_checked(len).ok_or(Failure::Corrupt)?;
        self.input = rest;
        Ok(data)
    }

    fn flush(&mut self) -> Result<()> {
        self.prose.flush(&mut self.bytes, self.group)
    }

    fn byte(&mut self, b: u8) {
        if self.skip_bytes > 0 {
            self.skip_bytes -= 1;
        } else if !self.group.skip && !self.group.hidden {
            self.bytes.push(b);
        }
    }

    fn symbol(&mut self, c: char) -> Result<()> {
        if self.skip_bytes > 0 {
            self.skip_bytes -= 1;
        } else {
            self.flush()?;
            self.prose.push(c, self.group);
        }
        Ok(())
    }

    fn control(&mut self) -> Result<()> {
        let first = *self.input.first().ok_or(Failure::Corrupt)?;
        if !first.is_ascii_alphabetic() {
            self.take(1)?;
            match first {
                b'\'' => {
                    let encoded =
                        std::str::from_utf8(self.take(2)?).map_err(|_| Failure::Corrupt)?;
                    let value = u8::from_str_radix(encoded, 16).map_err(|_| Failure::Corrupt)?;
                    self.byte(value);
                }
                b'\\' | b'{' | b'}' => self.byte(first),
                b'~' => self.symbol('\u{a0}')?,
                b'_' => self.symbol('\u{2011}')?,
                b'\n' | b'\r' => self.symbol('\n')?,
                b'*' => {
                    self.flush()?;
                    self.group.skip = true;
                }
                _ => (),
            }
            return Ok(());
        }
        self.flush()?;
        let len = self
            .input
            .iter()
            .take_while(|b| b.is_ascii_alphabetic())
            .count();
        let (word, rest) = self.input.split_at(len);
        self.input = rest;
        let negative = usize::from(self.input.first() == Some(&b'-'));
        let len = negative
            + self.input[negative..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count();
        let arg = if len != 0 {
            let s = std::str::from_utf8(self.take(len)?).map_err(|_| Failure::Corrupt)?;
            Some(s.parse::<i64>().map_err(|_| Failure::Corrupt)?)
        } else {
            None
        };
        if self.input.first() == Some(&b' ') {
            self.take(1)?;
        }
        // Even a destination being skipped can contain literal binary braces.
        if word == b"bin" {
            let bytes =
                usize::try_from(arg.ok_or(Failure::Corrupt)?).map_err(|_| Failure::Corrupt)?;
            self.take(bytes)?;
            return Ok(());
        }
        if self.group.skip {
            return Ok(());
        }
        let enabled = arg != Some(0);
        let g = &mut self.group;
        match word {
            b"fonttbl" | b"colortbl" | b"stylesheet" | b"info" | b"filetbl" | b"listtable"
            | b"listoverridetable" | b"listtext" | b"pntext" | b"header" | b"headerl"
            | b"headerr" | b"headerf" | b"footer" | b"footerl" | b"footerr" | b"footerf"
            | b"fldinst" | b"xmlopen" | b"xmlclose" | b"generator" | b"annotation"
            | b"datastore" | b"themedata" | b"rsidtbl" | b"latentstyles" | b"expandedcolortbl"
            | b"shp" | b"nonshppict" => g.skip = true,
            b"object" | b"pict" | b"NeXTGraphic" => {
                self.prose.push('\u{fffc}', *g);
                g.skip = true;
            }
            b"v" => g.hidden = enabled,
            b"plain" => {
                g.style = Style::default();
                g.hidden = false;
            }
            b"b" => g.style = g.style.with(Mark::Bold, enabled),
            b"i" => g.style = g.style.with(Mark::Italic, enabled),
            b"ul" | b"ulw" | b"uldb" => g.style = g.style.with(Mark::Underline, enabled),
            b"ulnone" => g.style = g.style.with(Mark::Underline, false),
            b"strike" | b"striked" => g.style = g.style.with(Mark::Strike, enabled),
            b"highlight" => g.style = g.style.with(Mark::Highlight, enabled),
            b"ansi" => g.encoding = WINDOWS_1252,
            b"mac" => g.encoding = MACINTOSH,
            b"ansicpg" => {
                let codepage = arg.ok_or(Failure::Corrupt)?;
                g.encoding = match codepage {
                    65001 => UTF_8,
                    10000 => MACINTOSH,
                    _ => Encoding::for_label(format!("windows-{codepage}").as_bytes()).ok_or_else(
                        || Failure::Message(format!("Codificación RTF no admitida ({codepage}).")),
                    )?,
                }
            }
            b"uc" => {
                g.fallback =
                    u8::try_from(arg.ok_or(Failure::Corrupt)?).map_err(|_| Failure::Corrupt)?
            }
            b"u" => {
                let n = arg
                    .filter(|v| (-32768..=65535).contains(v))
                    .ok_or(Failure::Corrupt)?;
                self.prose.unicode(n as u16, *g)?;
                self.skip_bytes = g.fallback;
            }
            b"par" | b"line" | b"row" | b"page" | b"sect" => self.symbol('\n')?,
            b"tab" | b"cell" => self.symbol('\t')?,
            b"emdash" => self.symbol('—')?,
            b"endash" => self.symbol('–')?,
            b"lquote" => self.symbol('‘')?,
            b"rquote" => self.symbol('’')?,
            b"ldblquote" => self.symbol('“')?,
            b"rdblquote" => self.symbol('”')?,
            b"bullet" => self.symbol('•')?,
            _ => (),
        }
        Ok(())
    }
}

pub(crate) fn read(data: &[u8]) -> Result<Document> {
    let input = data
        .strip_prefix(b"\xef\xbb\xbf")
        .unwrap_or(data)
        .trim_ascii();
    if !input.starts_with(b"{\\rtf1") {
        return Err(Failure::Corrupt);
    }
    let mut reader = Reader {
        input,
        group: Group::default(),
        skip_bytes: 0,
        bytes: Vec::new(),
        prose: Prose::default(),
    };
    let mut stack = Vec::new();
    while !reader.input.is_empty() {
        match reader.take(1)?[0] {
            b'{' => {
                reader.flush()?;
                if stack.len() >= 128 {
                    return Err(Failure::Corrupt);
                }
                stack.push(reader.group);
                reader.skip_bytes = 0;
            }
            b'}' => {
                reader.flush()?;
                reader.group = stack.pop().ok_or(Failure::Corrupt)?;
                reader.skip_bytes = 0;
                if stack.is_empty() && !reader.input.trim_ascii().is_empty() {
                    return Err(Failure::Corrupt);
                }
            }
            b'\\' => reader.control()?,
            b'\n' | b'\r' => (),
            b => reader.byte(b),
        }
    }
    if !stack.is_empty() {
        return Err(Failure::Corrupt);
    }
    reader.prose.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_formatting_and_utf16_surrogate_pairs_use_scalar_offsets() {
        let doc = read(
            br"{\rtf1\ansi{\fonttbl{\f0 Georgia;}}\uc1
O\'ed {\b una {\i voz}} \u-10180?\u-8423?\par
\ul Tarde\ulnone .\par}",
        )
        .unwrap();
        assert_eq!(doc.text(), "Oí una voz 🌙\nTarde.");
        assert!(doc.style_at(3).has(Mark::Bold));
        assert!(doc.style_at(8).has(Mark::Italic));
        assert!(!doc.style_at(11).has(Mark::Bold));
        assert!(doc.style_at(13).has(Mark::Underline));
        assert!(!doc.style_at(18).has(Mark::Underline));
    }

    #[test]
    fn fields_and_embedded_objects_are_inert() {
        let doc = read(br"{\rtf1{\*\ignored No mostrar}{\field{\*\fldinst HYPERLINK xyz}{\fldrslt Mar}}{\pict\bin4 {}{}{data}}\tab \{casa\}\\\emdash fin}").unwrap();
        assert_eq!(doc.text(), "Mar\u{fffc}\t{casa}\\—fin");
    }

    #[test]
    fn decodes_ansi_and_multibyte_hex_escapes() {
        let doc =
            read(br"{\rtf1\ansicpg1251 \'c4\'e0 {\ansicpg65001 \'c3\'91} \uc0\u23478}").unwrap();
        assert_eq!(doc.text(), "Да Ñ 家");
    }

    #[test]
    fn rejects_truncation_invalid_binary_and_unsupported_input() {
        for input in [
            r"plain",
            r"{\rtf1 an unfinished group",
            r"{\rtf1\'x2}",
            r"{\rtf1\bin42 {}}",
            r"{\rtf1\ansicpg11111 text}",
            r"{\rtf1\u-10180?}",
            r"{\rtf1}\par",
            r"{\rtf1\bin-10 }",
        ] {
            assert!(read(input.as_bytes()).is_err(), "{input}");
        }
    }
}
