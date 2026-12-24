//! A fixed set of non-overlapping matches. Inserted text is never searched
//! again in this pass, even if it contains the search term.
use super::{Document, Span, push, starts};
use crate::Query;
use ropey::RopeBuilder;
use std::borrow::Cow;
use std::{ops::Range, sync::Arc};

/// Keep a bounded window of locations. The unvisited suffix is scanned lazily
/// when the reader advances, or streamed directly through "replace all".
#[derive(Clone)]
pub struct Replacements {
    doc: Document,
    query: Arc<Query>,
    // Only regex-based options need a contiguous UTF-8 source. Its byte
    // offsets stay fixed while edits move the document's scalar offsets.
    source: Option<Arc<String>>,
    page: Vec<Occurrence>,
    tail: usize,
    byte_tail: usize,
    remaining: usize,
}

#[derive(Clone)]
struct Occurrence {
    range: Range<usize>,
    bytes: Range<usize>,
}

#[derive(Debug, thiserror::Error)]
pub enum ReplaceError {
    #[error("No quedan coincidencias para reemplazar.")]
    Missing,
    #[error("El resultado es demasiado grande para una escena. Acorta el reemplazo.")]
    TooLarge,
    #[error(
        "Ese grupo no existe en la expresión. Usa $1, ${{nombre}} o $$ para un signo de dólar."
    )]
    Capture,
}

/// A single splice can follow the current notes. A batch needs the exact
/// set it projected, including the case where there were no notes yet.
pub(crate) enum CommentMapping {
    Single,
    Empty,
    Projected(crate::Comments, crate::Comments),
}

/// One undoable operation prepared away from the UI thread.
pub struct Replacement {
    pub(crate) before: Document,
    pub(crate) after: Document,
    pub(crate) replaced: Range<usize>,
    pub(crate) inserted: usize,
    pub(crate) caret: usize,
    pub(crate) changed: bool,
    pub(crate) tracked: CommentMapping,
}

impl Replacement {
    pub fn changed(&self) -> bool {
        self.changed
    }
}

impl Document {
    pub(crate) fn same_source(&self, other: &Self) -> bool {
        // A planning view can load the same scene separately from disk.
        self.same_text(other)
            && (Arc::ptr_eq(&self.pictures, &other.pictures) || self.pictures == other.pictures)
            && (Arc::ptr_eq(&self.spans, &other.spans) || self.spans == other.spans)
    }
}

impl Replacements {
    const WINDOW: usize = 500;

    pub fn new(doc: Document, query: Arc<Query>) -> Self {
        let source =
            matches!(query.as_ref(), Query::Expression { .. }).then(|| Arc::new(doc.text()));
        let mut result = Self {
            doc,
            query,
            source,
            page: vec![],
            tail: 0,
            byte_tail: 0,
            remaining: 0,
        };
        let mut page = Vec::new();
        let mut remaining = 0;
        for hit in result.rest() {
            if remaining < Self::WINDOW {
                page.push(hit);
            }
            remaining += 1;
        }
        if let Some(last) = page.last() {
            result.tail = last.range.end;
            result.byte_tail = last.bytes.end;
        }
        result.remaining = remaining;
        result.page = page;
        result
    }

    pub fn body(&self) -> &Document {
        &self.doc
    }
    pub fn remaining(&self) -> usize {
        self.remaining
    }
    pub fn visible(&self) -> usize {
        self.page.len()
    }
    pub fn range(&self, index: usize) -> Option<Range<usize>> {
        self.page.get(index).map(|hit| hit.range.clone())
    }

    fn rest(&self) -> Box<dyn Iterator<Item = Occurrence> + '_> {
        match self.query.as_ref() {
            Query::Literal(pattern) => Box::new(
                self.doc
                    .matches_from(pattern, self.tail)
                    .map(|range| Occurrence { range, bytes: 0..0 }),
            ),
            Query::Expression { expression, .. } => {
                let text = self.source.as_ref().unwrap();
                let mut cursor = self.byte_tail;
                let mut previous = cursor;
                let mut offset = self.tail;
                Box::new(std::iter::from_fn(move || {
                    loop {
                        // Retain the original context for multiline anchors,
                        // word boundaries and capture groups after edits.
                        let m = expression.find_at(text, cursor)?;
                        if m.is_empty() {
                            cursor = m.end() + text[m.end()..].chars().next()?.len_utf8();
                            continue;
                        }
                        let start = offset + text[previous..m.start()].chars().count();
                        offset = start + m.as_str().chars().count();
                        cursor = m.end();
                        previous = cursor;
                        return Some(Occurrence {
                            range: start..offset,
                            bytes: m.range(),
                        });
                    }
                }))
            }
        }
    }

    fn validate(&self, text: &str, count: usize) -> Result<(), ReplaceError> {
        if let Query::Expression {
            expression,
            captures: true,
        } = self.query.as_ref()
            && text.contains('$')
        {
            // Captures::expand silently drops unknown group references. A typo
            // in a name must never erase a whole scene's matches.
            let mut rest = text;
            while let Some((_, tail)) = rest.split_once('$') {
                if let Some(tail) = tail.strip_prefix('$') {
                    rest = tail;
                    continue;
                }
                let key;
                if let Some(braced) = tail.strip_prefix('{') {
                    (key, rest) = braced.split_once('}').ok_or(ReplaceError::Capture)?;
                } else {
                    let len = tail
                        .bytes()
                        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                        .count();
                    (key, rest) = tail.split_at(len);
                    if key.is_empty() {
                        continue;
                    }
                }
                if !key
                    .parse::<usize>()
                    .is_ok_and(|n| n < expression.captures_len())
                    && !expression.capture_names().flatten().any(|name| name == key)
                {
                    return Err(ReplaceError::Capture);
                }
            }
        } else if text.len().saturating_mul(count) > 1_000_000_000 {
            // A single SQLite record cannot hold this replacement alone.
            return Err(ReplaceError::TooLarge);
        }
        Ok(())
    }

    fn expand<'a>(&self, hit: &Occurrence, text: &'a str) -> Cow<'a, str> {
        if let Query::Expression {
            expression,
            captures: true,
        } = self.query.as_ref()
            && text.contains('$')
        {
            let source = self.source.as_ref().unwrap();
            let captures = expression.captures_at(source, hit.bytes.start).unwrap();
            let mut value = String::new();
            captures.expand(text, &mut value);
            Cow::Owned(value)
        } else {
            Cow::Borrowed(text)
        }
    }

    pub fn replace_one(&mut self, index: usize, text: &str) -> Result<Replacement, ReplaceError> {
        self.validate(text, 1)?;
        let hit = self.page.get(index).ok_or(ReplaceError::Missing)?;
        let text = self.expand(hit, text);
        let range = self.page.remove(index).range;
        self.remaining -= 1;
        let before = self.doc.clone();
        let inserted = text.chars().count();
        let changed = self.doc.rope.slice(range.clone()) != text.as_ref();
        if changed {
            let style = self.doc.style_at(range.start);
            self.doc.replace(range.clone(), &text, style);
            for hit in &mut self.page[index..] {
                hit.range.start = hit.range.start - range.len() + inserted;
                hit.range.end = hit.range.end - range.len() + inserted;
            }
            self.tail = self.tail - range.len() + inserted;
        }
        if self.page.len() < self.remaining {
            let next = self
                .rest()
                .next()
                .expect("remaining match in the unvisited suffix");
            self.tail = next.range.end;
            self.byte_tail = next.bytes.end;
            self.page.push(next);
        }
        Ok(Replacement {
            before,
            after: self.doc.clone(),
            caret: range.start + inserted,
            tracked: CommentMapping::Single,
            replaced: range,
            inserted,
            changed,
        })
    }

    pub fn replace_all(&mut self, text: &str) -> Result<Replacement, ReplaceError> {
        self.replace_with_comments(text, None)
    }
    pub fn replace_with_comments(
        &mut self,
        text: &str,
        comments: Option<&crate::Comments>,
    ) -> Result<Replacement, ReplaceError> {
        let first = self.page.first().ok_or(ReplaceError::Missing)?.range.start;
        if self.remaining == 1 {
            return self.replace_one(0, text);
        }
        self.validate(text, self.remaining)?;
        let mut tracked = comments
            .filter(|set| !set.all().is_empty())
            .map(|notes| (notes.clone(), crate::comments::Projection::new(notes)));
        let mut output = Assembly::default();
        let mut last = 0;
        let mut caret = None;
        let mut chars = self.doc.chunks().flat_map(str::chars);
        let mut bytes = 0usize;
        for hit in self
            .page
            .iter()
            .cloned()
            .chain(self.rest().take(self.remaining - self.page.len()))
        {
            let text = self.expand(&hit, text);
            bytes = bytes.saturating_add(text.len());
            if bytes > 1_000_000_000 {
                return Err(ReplaceError::TooLarge);
            }
            let area = hit.range;
            let width = text.chars().count();
            caret.get_or_insert(first + width);
            output.keep(&self.doc, last..area.start, &mut chars);
            last = area.end;
            // An identical spelling must not flatten mixed styles.
            if (!self.doc.spans.is_empty() || !self.doc.pictures.is_empty() || tracked.is_some())
                && self.doc.rope.slice(area.clone()) == text.as_ref()
            {
                output.keep(&self.doc, area, &mut chars);
                continue;
            }
            if let Some((_, projection)) = &mut tracked {
                projection.replace(area.clone(), output.len..output.len + width);
            }
            let style = self.doc.style_at(area.start);
            push(&mut output.spans, output.len..output.len + width, style);
            output.len += width;
            output.rope.append(&text);
            chars.nth(area.len() - 1);
        }
        let inserted = output.len - first;
        output.keep(&self.doc, last..self.doc.len(), &mut chars);
        drop(chars);
        let after = output.finish();
        let changed = !self.doc.same_source(&after);
        let tracked = tracked.map_or(CommentMapping::Empty, |(notes, projection)| {
            CommentMapping::Projected(notes, projection.finish(self.doc.len(), after.len()))
        });
        let before = std::mem::replace(&mut self.doc, after.clone());
        self.remaining = 0;
        self.page.clear();
        self.source = None;
        Ok(Replacement {
            before,
            after,
            replaced: first..last,
            tracked,
            inserted,
            caret: caret.unwrap(),
            changed,
        })
    }
}

/// Stream one rope into another without splicing the entire style table per
/// match or storing a vector with one entry per word of the manuscript.
#[derive(Default)]
struct Assembly {
    rope: RopeBuilder,
    pictures: std::collections::BTreeMap<usize, super::Illustration>,
    spans: Vec<Span>,
    len: usize,
    buffer: String,
}
impl Assembly {
    fn keep(
        &mut self,
        source: &Document,
        range: Range<usize>,
        chars: &mut impl Iterator<Item = char>,
    ) {
        if range.is_empty() {
            return;
        }
        for (&pos, image) in source.pictures.range(range.clone()) {
            self.pictures
                .insert(self.len + (pos - range.start), image.clone());
        }
        let first = source.spans.partition_point(|s| s.range.end <= range.start);
        for span in &source.spans[first..] {
            if span.range.start >= range.end {
                break;
            }
            let start = self.len + span.range.start.saturating_sub(range.start);
            let end = self.len + (span.range.end.min(range.end) - range.start);
            push(&mut self.spans, start..end, span.style);
        }
        self.len += range.len();
        for c in chars.take(range.len()) {
            self.buffer.push(c);
            if self.buffer.len() >= 8192 {
                self.rope.append(&self.buffer);
                self.buffer.clear();
            }
        }
        self.rope.append(&self.buffer);
        self.buffer.clear();
    }

    fn finish(self) -> Document {
        let rope = self.rope.finish();
        Document {
            words: starts(rope.chunks().flat_map(str::chars), false),
            rope,
            spans: Arc::new(self.spans),
            pictures: Arc::new(self.pictures),
        }
    }
}
