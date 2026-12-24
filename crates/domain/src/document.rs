//! Positions are Unicode scalar offsets. Only the platform boundary uses UTF-16.
mod changes;
mod illustration;
pub use illustration::{Illustration, OBJECT, PictureAlignment, PictureFormat, PictureLayout};
mod replacements;
pub use changes::{PassageChange, TextChanges};
pub(crate) use replacements::CommentMapping;
pub use replacements::{ReplaceError, Replacement, Replacements};
use ropey::Rope;
use std::{ops::Range, sync::Arc};
use unicode_segmentation::{GraphemeCursor, GraphemeIncomplete};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mark {
    Bold = 1,
    Italic = 2,
    Underline = 4,
    Strike = 8,
    Highlight = 16,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style(u8);

#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("El formato del texto no es válido.")]
pub struct InvalidSpan;

impl Style {
    pub fn from_bits(bits: u8) -> Result<Self, InvalidSpan> {
        (bits & !31 == 0).then_some(Self(bits)).ok_or(InvalidSpan)
    }
    pub(crate) fn cover(self, len: usize) -> Vec<Span> {
        if len == 0 || self == Self::default() {
            Vec::new()
        } else {
            vec![Span::new(0..len, self)]
        }
    }
    pub fn bits(self) -> u8 {
        self.0
    }
    pub fn has(self, mark: Mark) -> bool {
        self.0 & mark as u8 != 0
    }
    pub fn with(self, mark: Mark, on: bool) -> Self {
        let mask = mark as u8;
        Self(if on { self.0 | mask } else { self.0 & !mask })
    }
}

/// A non-empty half-open run. Unstyled regions are implicit on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    range: Range<usize>,
    style: Style,
}

impl Span {
    pub fn new(range: Range<usize>, style: Style) -> Self {
        Self { range, style }
    }
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }
    pub fn style(&self) -> Style {
        self.style
    }
}

fn push(spans: &mut Vec<Span>, range: Range<usize>, style: Style) {
    if range.is_empty() || style == Style::default() {
        return;
    }
    if let Some(last) = spans.last_mut()
        && last.range.end == range.start
        && last.style == style
    {
        last.range.end = range.end;
        return;
    }
    spans.push(Span::new(range, style));
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '\u{300}'..='\u{36f}')
}

fn starts(chars: impl Iterator<Item = char>, mut inside: bool) -> usize {
    let mut count = 0;
    for c in chars {
        let next = word(c);
        count += usize::from(!inside && next);
        inside = next;
    }
    count
}

/// Copy-on-write text and sparse inline formatting. Clones share the text tree.
#[derive(Clone, Debug, Default)]
pub struct Document {
    pictures: Arc<std::collections::BTreeMap<usize, Illustration>>,
    rope: Rope,
    spans: Arc<Vec<Span>>,
    words: usize,
}

impl From<&str> for Document {
    fn from(text: &str) -> Self {
        Self {
            rope: Rope::from_str(text),
            words: starts(text.chars(), false),
            pictures: Arc::default(),
            spans: Arc::default(),
        }
    }
}

impl Document {
    pub fn from_parts(text: &str, spans: Vec<Span>) -> Result<Self, InvalidSpan> {
        let mut doc = Self::from(text);
        Self::validate(doc.len(), &spans)?;
        let mut normalized = Vec::with_capacity(spans.len());
        for span in spans {
            push(&mut normalized, span.range, span.style);
        }
        doc.spans = Arc::new(normalized);
        Ok(doc)
    }

    pub(crate) fn validate(len: usize, spans: &[Span]) -> Result<(), InvalidSpan> {
        let mut pos = 0;
        for span in spans {
            if span.range.is_empty() || span.range.start < pos || span.range.end > len {
                return Err(InvalidSpan);
            }
            pos = span.range.end;
        }
        Ok(())
    }

    pub(crate) fn same_text(&self, other: &Self) -> bool {
        self.rope.is_instance(&other.rope) || self.rope == other.rope
    }
    pub fn len(&self) -> usize {
        self.rope.len_chars()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn bytes(&self) -> usize {
        self.rope.len_bytes()
    }
    pub fn words(&self) -> usize {
        self.words
    }
    /// Count words as if the selected fragment were a separate document.
    /// A word cut by the left edge still belongs to the fragment.
    pub fn words_in(&self, range: Range<usize>) -> usize {
        let end = range.end.min(self.len());
        if range.start >= end {
            return 0;
        }
        let left = range.start != 0 && word(self.rope.char(range.start - 1));
        let partial = left && word(self.rope.char(range.start));
        self.word_starts(range.start..end, left) + usize::from(partial)
    }

    /// Count actual word starts in the original document. The cached total
    /// makes replacing an entire manuscript independent of its old length.
    fn word_starts(&self, range: Range<usize>, left: bool) -> usize {
        let count = |part: Range<usize>, inside| {
            if part.is_empty() {
                0
            } else {
                starts(self.rope.slice(part).chunks().flat_map(str::chars), inside)
            }
        };
        let len = self.len();
        if range.len() <= len / 2 {
            return count(range, left);
        }
        let inside = range.end < len && word(self.rope.char(range.end - 1));
        self.words - count(0..range.start, false) - count(range.end..len, inside)
    }

    pub fn spans(&self) -> &[Span] {
        &self.spans
    }
    pub fn matches<'a>(
        &'a self,
        pattern: &'a crate::Pattern,
    ) -> impl Iterator<Item = Range<usize>> + 'a {
        self.matches_from(pattern, 0)
    }
    fn matches_from<'a>(
        &'a self,
        pattern: &'a crate::Pattern,
        start: usize,
    ) -> impl Iterator<Item = Range<usize>> + 'a {
        let chars = self.rope.slice(start..).chunks().flat_map(str::chars);
        pattern
            .ranges(chars)
            .map(move |r| start + r.start..start + r.end)
    }
    /// Borrow the UTF-8 fragments without flattening a full manuscript.
    pub fn chunks(&self) -> impl Iterator<Item = &str> {
        self.rope.chunks()
    }
    pub fn text(&self) -> String {
        self.rope.to_string()
    }
    pub fn slice(&self, range: Range<usize>) -> String {
        self.rope.slice(range).to_string()
    }
    pub fn char_at(&self, at: usize) -> Option<char> {
        self.rope.get_char(at)
    }
    pub fn byte(&self, at: usize) -> usize {
        self.rope.char_to_byte(at.min(self.len()))
    }
    pub fn to_utf16(&self, at: usize) -> usize {
        self.rope.char_to_utf16_cu(at.min(self.len()))
    }
    pub fn from_utf16(&self, at: usize) -> usize {
        self.rope.utf16_cu_to_char(at.min(self.rope.len_utf16_cu()))
    }
    pub fn lines(&self) -> usize {
        self.rope.len_lines()
    }
    pub fn line_at(&self, at: usize) -> usize {
        self.rope.char_to_line(at.min(self.len()))
    }
    pub fn line_range(&self, number: usize) -> Range<usize> {
        if number >= self.lines() {
            return self.len()..self.len();
        }
        let start = self.rope.line_to_char(number);
        let end = if number + 1 == self.lines() {
            self.len()
        } else {
            self.rope.line_to_char(number + 1) - 1
        };
        start..end
    }

    /// Ask for adjoining chunks only when a grapheme spans a Rope leaf.
    pub fn boundary(&self, at: usize, forward: bool) -> usize {
        let byte = self.byte(at);
        let mut cursor = GraphemeCursor::new(byte, self.bytes(), true);
        let (mut chunk, mut offset, ..) = self.rope.chunk_at_byte(byte);
        loop {
            let result = if forward {
                cursor.next_boundary(chunk, offset)
            } else {
                cursor.prev_boundary(chunk, offset)
            };
            let seek = match result {
                Ok(Some(byte)) => return self.rope.byte_to_char(byte),
                Ok(None) => return if forward { self.len() } else { 0 },
                Err(GraphemeIncomplete::NextChunk) => offset + chunk.len(),
                Err(GraphemeIncomplete::PrevChunk) => offset - 1,
                Err(GraphemeIncomplete::PreContext(end)) => {
                    let (context, base, ..) = self.rope.chunk_at_byte(end - 1);
                    cursor.provide_context(&context[..end - base], base);
                    continue;
                }
                Err(GraphemeIncomplete::InvalidOffset) => return at.min(self.len()),
            };
            (chunk, offset, ..) = self.rope.chunk_at_byte(seek);
        }
    }

    pub fn word_boundary(&self, at: usize, forward: bool) -> usize {
        let mut pos = at.min(self.len());
        if forward {
            for c in self.rope.chars_at(pos) {
                if !word(c) {
                    break;
                }
                pos += 1;
            }
            for c in self.rope.chars_at(pos) {
                if word(c) {
                    break;
                }
                pos += 1;
            }
        } else {
            for c in self.rope.chars_at(pos).reversed() {
                if word(c) {
                    break;
                }
                pos -= 1;
            }
            for c in self.rope.chars_at(pos).reversed() {
                if !word(c) {
                    break;
                }
                pos -= 1;
            }
        }
        pos
    }

    pub fn word_at(&self, at: usize) -> Range<usize> {
        if self.is_empty() {
            return 0..0;
        }
        let at = at.min(self.len() - 1);
        if !word(self.rope.char(at)) {
            let end = self.boundary(at, true);
            return self.boundary(end, false)..end;
        }
        let left = self
            .rope
            .chars_at(at)
            .reversed()
            .take_while(|c| word(*c))
            .count();
        let right = self.rope.chars_at(at).take_while(|c| word(*c)).count();
        at - left..at + right
    }

    pub fn style_at(&self, pos: usize) -> Style {
        let ix = self.spans.partition_point(|s| s.range.end <= pos);
        self.spans
            .get(ix)
            .filter(|s| s.range.contains(&pos))
            .map_or(Style::default(), Span::style)
    }

    /// Only walk spans intersecting this fragment. Includes unstyled gaps.
    pub fn runs(&self, range: Range<usize>) -> Vec<Span> {
        let mut runs = Vec::new();
        let mut pos = range.start;
        let ix = self.spans.partition_point(|s| s.range.end <= pos);
        for span in &self.spans[ix..] {
            if span.range.start >= range.end {
                break;
            }
            if pos < span.range.start {
                runs.push(Span::new(pos..span.range.start, Style::default()));
                pos = span.range.start;
            }
            let end = span.range.end.min(range.end);
            runs.push(Span::new(pos..end, span.style));
            pos = end;
        }
        if pos < range.end {
            runs.push(Span::new(pos..range.end, Style::default()));
        }
        runs
    }

    fn splice_styles(&mut self, range: Range<usize>, new_len: usize, replacement: Vec<Span>) {
        if self.spans.is_empty() && replacement.iter().all(|s| s.style == Style::default()) {
            return;
        }
        if self
            .spans
            .last()
            .is_some_and(|s| s.range.end <= range.start)
            && replacement.iter().all(|s| s.style == Style::default())
        {
            return;
        }
        let before = self.spans.partition_point(|s| s.range.start < range.start);
        let after = self.spans.partition_point(|s| s.range.end <= range.end);
        let retained = before + (self.spans.len() - after);
        let mut spans = Vec::with_capacity(retained + replacement.len());
        for s in &self.spans[..before] {
            push(
                &mut spans,
                s.range.start..s.range.end.min(range.start),
                s.style,
            );
        }
        for s in replacement {
            push(&mut spans, s.range, s.style);
        }
        let tail = range.start + new_len;
        for s in &self.spans[after..] {
            push(
                &mut spans,
                tail + s.range.start.saturating_sub(range.end)..tail + (s.range.end - range.end),
                s.style,
            );
        }
        self.spans = Arc::new(spans);
    }

    pub(crate) fn replace(&mut self, range: Range<usize>, text: &str, style: Style) -> usize {
        let len = text.chars().count();
        self.replace_parts(range, text, len, style.cover(len))
    }

    /// Spans are relative to the incoming text. Only word starts inside
    /// this interval and the very next character can change.
    pub(crate) fn replace_parts(
        &mut self,
        range: Range<usize>,
        text: &str,
        len: usize,
        mut spans: Vec<Span>,
    ) -> usize {
        let start = range.start;
        let left = start != 0 && word(self.rope.char(start - 1));
        let right = self.rope.get_char(range.end);
        let removed = if range.is_empty() {
            usize::from(!left && right.is_some_and(word))
        } else {
            self.word_starts(start..range.end + usize::from(right.is_some()), left)
        };
        let inserted = starts(text.chars().chain(right), left);
        self.words = self.words - removed + inserted;
        if !range.is_empty() {
            self.rope.remove(range.clone());
        }
        self.rope.insert(start, text);
        for span in &mut spans {
            span.range.start += start;
            span.range.end += start;
        }
        self.splice_pictures(range.clone(), len);
        self.splice_styles(range, len, spans);
        start + len
    }

    pub fn format(&mut self, range: Range<usize>, mark: Mark, on: bool) {
        if range.is_empty() || range.end > self.len() {
            return;
        }
        let mut runs = self.runs(range.clone());
        for run in &mut runs {
            run.style = run.style.with(mark, on);
        }
        let len = range.len();
        self.splice_styles(range, len, runs);
    }
}
