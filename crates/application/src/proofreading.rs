//! Proofreading operates on an immutable snapshot of one scene. Ranges are
//! scalar offsets in the original text, even for decomposed accents.
use crate::{SharedSpeller, Workspace};
use lunita_domain::{Document, Id, Splice, Vocabulary, normalized};
use std::{collections::HashMap, ops::Range, sync::Arc};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    Spelling,
    Repeated { first: usize, remove_from: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub range: Range<usize>,
    pub finding: Finding,
}

impl Issue {
    /// A duplicate depends on both words and the whitespace in between.
    /// Never hide a new issue just because it occupies an old position.
    pub fn follow(&mut self, edit: Splice) -> bool {
        let start = match self.finding {
            Finding::Repeated { first, .. } => first,
            Finding::Spelling => self.range.start,
        };
        if edit.untouched(start..self.range.end).is_none() {
            return false;
        }
        if let Finding::Repeated { first, remove_from } = &mut self.finding {
            *first = edit.map(*first);
            *remove_from = edit.map(*remove_from);
        }
        self.range = edit.map(self.range.start)..edit.map(self.range.end);
        true
    }

    /// Highlight just the duplicate but remove its preceding blank with it.
    pub fn edit_range(&self) -> Range<usize> {
        match self.finding {
            Finding::Repeated { remove_from, .. } => remove_from..self.range.end,
            Finding::Spelling => self.range.clone(),
        }
    }
}

#[derive(Clone)]
pub struct Proofreader {
    language: SharedSpeller,
    vocabulary: Vocabulary,
    ignored: Vocabulary,
    dismissed: Option<Arc<Vec<Issue>>>,
}

impl Workspace {
    pub fn proofreader(&self, language: &SharedSpeller) -> Proofreader {
        self.proofreader_for(self.selected(), language)
    }
    pub fn proofreader_for(&self, id: Id, language: &SharedSpeller) -> Proofreader {
        Proofreader {
            dismissed: self.dismissed(id),
            language: Arc::clone(language),
            vocabulary: self.project().vocabulary().clone(),
            ignored: self.ignored().clone(),
        }
    }
}

// Overlap prevents partial words, truncated URLs and repeats split across
// chunks. A long run without blanks is never flattened.
const CONTEXT: usize = 256;
const BLOCK: usize = 8192;

fn letter(c: char) -> bool {
    c.is_alphabetic() || matches!(c, '\u{300}'..='\u{36f}')
}

fn protected(token: &str) -> bool {
    let bare = token.trim_matches(|c: char| !c.is_alphanumeric());
    token.contains(['@', '/', '\\', '#', '_', '=', '\u{60}'])
        || token.chars().any(char::is_numeric)
        || bare.contains(['.', '\'', '’', ':'])
        || bare.chars().count() > CONTEXT / 2
}

fn same_word(previous: &str, spelling: &str) -> bool {
    if previous.is_ascii() && spelling.is_ascii() {
        return previous.eq_ignore_ascii_case(spelling);
    }
    normalized(previous)
        .chars()
        .flat_map(char::to_lowercase)
        .eq(spelling.chars().flat_map(char::to_lowercase))
}

fn is_word(word: &str) -> bool {
    let mut n = 0;
    let mut acronym = true;
    for c in word.chars() {
        if !(c.is_alphabetic() && matches!(u32::from(c), 0x41..=0x024f | 0x1e00..=0x1eff)) {
            return false;
        }
        n += 1;
        acronym &= c.is_uppercase();
    }
    (2..=Vocabulary::MAX_LETTERS).contains(&n) && !(acronym && n <= 4)
}

impl Proofreader {
    fn excluded(&self, word: &str) -> bool {
        self.vocabulary.contains(word) || self.ignored.contains(word)
    }

    /// Only call on a just-typed word boundary. Never run suggestions, parse
    /// a dictionary or scan a whole line while typing.
    pub fn automatic(&self, doc: &Document, end: usize) -> Option<(Range<usize>, String)> {
        if end == 0 || end > doc.len() || doc.char_at(end).is_some_and(letter) {
            return None;
        }
        let base = end.saturating_sub(CONTEXT);
        let tail = doc.slice(base..end);
        let token = tail.split_whitespace().next_back()?;
        if !tail.ends_with(token) || (token.len() == tail.len() && base > 0) || protected(token) {
            return None;
        }
        let token = token.trim_start_matches(['—', '–', '«', '“', '¿', '¡', '(', '[', '"', '‘']);
        let word = token.trim_end_matches([
            ',', '.', ';', '!', '?', ':', '…', '»', '”', '’', ')', ']', '"', '—',
        ]);
        if word.len() < 3 || !word.chars().all(letter) {
            return None;
        }
        let spelling = normalized(word);
        if !is_word(&spelling) || self.excluded(&spelling) {
            return None;
        }
        let replacement = self.language.automatic(&spelling)?;
        let start = end - token.chars().count();
        Some((start..start + word.chars().count(), replacement))
    }

    pub fn suggestions(&self, word: &str) -> Vec<String> {
        let word = normalized(word);
        if self.excluded(&word) {
            return Vec::new();
        }
        let mut suggestions = self.language.suggestions(&word);
        let mut position =
            usize::from(self.language.automatic(&word).is_some() && !suggestions.is_empty());
        for name in self.vocabulary.similar(&word).take(2) {
            if !suggestions.iter().any(|s| s == name) {
                suggestions.insert(position, name.to_owned());
                position += 1;
            }
        }
        suggestions.truncate(5);
        suggestions
    }

    /// Each word is owned by the block containing its first letter.
    pub fn issues(&self, doc: &Document, range: Range<usize>) -> Vec<Issue> {
        let mut findings = Vec::new();
        let mut cache = HashMap::new();
        let end = range.end.min(doc.len());
        let mut start = range.start;
        while start < end {
            let limit = (start + BLOCK).min(end);
            self.block(doc, start..limit, &mut cache, &mut findings);
            start = limit;
        }
        findings
    }

    /// Include the word touching the caret even when review starts mid-word.
    /// This bounded query also works before the first viewport scan completes.
    pub fn at(&self, doc: &Document, at: usize) -> Option<Issue> {
        if at > doc.len() {
            return None;
        }
        self.issues(doc, at.saturating_sub(CONTEXT / 2)..at + 1)
            .into_iter()
            .find(|issue| at <= issue.range.end)
    }

    /// Search forwards or backwards from a scalar offset, wrapping once.
    /// Empty pages are discarded and cancellation is checked between blocks.
    pub fn seek(
        &self,
        doc: &Document,
        from: usize,
        forward: bool,
        cancelled: impl Fn() -> bool,
    ) -> Option<Issue> {
        let at = from.min(doc.len());
        let ranges = if forward {
            [at..doc.len(), 0..at]
        } else {
            [0..at, at..doc.len()]
        };
        self.scan(doc, ranges, forward, cancelled)
    }

    pub(crate) fn scan(
        &self,
        doc: &Document,
        ranges: impl IntoIterator<Item = Range<usize>>,
        forward: bool,
        cancelled: impl Fn() -> bool,
    ) -> Option<Issue> {
        let mut cache = HashMap::new();
        let mut found = Vec::new();
        for mut span in ranges {
            span.end = span.end.min(doc.len());
            while !span.is_empty() {
                if cancelled() {
                    return None;
                }
                let part = if forward {
                    let head = span.start;
                    span.start = (head + BLOCK).min(span.end);
                    head..span.start
                } else {
                    let tail = span.end;
                    span.end = tail.saturating_sub(BLOCK).max(span.start);
                    span.end..tail
                };
                self.block(doc, part, &mut cache, &mut found);
                if !found.is_empty() {
                    return if forward {
                        found.into_iter().next()
                    } else {
                        found.pop()
                    };
                }
            }
        }
        None
    }

    fn block(
        &self,
        doc: &Document,
        range: Range<usize>,
        cache: &mut HashMap<String, bool>,
        out: &mut Vec<Issue>,
    ) {
        let start = range.start.saturating_sub(CONTEXT);
        let text = doc.slice(start..(range.end + CONTEXT).min(doc.len()));
        let mut offset = start;
        let mut previous: Option<(&str, usize)> = None;
        for part in text.split_inclusive(char::is_whitespace) {
            if offset >= range.end {
                break;
            }
            let token = part.trim_end();
            let mut pos = offset;
            offset += part.chars().count();
            if !token.is_empty() {
                if protected(token) {
                    previous = None;
                    continue;
                }
                for word in token.split_inclusive(|c| !letter(c)) {
                    let bare = word.trim_end_matches(|c| !letter(c));
                    let end = pos + bare.chars().count();
                    if !bare.is_empty() {
                        let spelling = normalized(bare);
                        let is_single = matches!(bare, "a" | "e" | "o" | "u" | "y");
                        if range.contains(&pos) && (is_single || is_word(&spelling)) {
                            let repeated = previous.filter(|(last, prev_end)| {
                                pos > *prev_end
                                    && pos - *prev_end <= 8
                                    && same_word(last, &spelling)
                            });
                            let finding = if let Some((last, remove_from)) = repeated {
                                // The two spellings may use different numbers of scalars.
                                let first = remove_from - last.chars().count();
                                Some(Finding::Repeated { first, remove_from })
                            } else if is_single {
                                None
                            } else {
                                let accepted = if let Some(value) = cache.get(spelling.as_ref()) {
                                    *value
                                } else {
                                    let value = self.excluded(&spelling)
                                        || self.language.accepts(&spelling);
                                    if cache.len() < 2048 {
                                        cache.insert(spelling.into_owned(), value);
                                    }
                                    value
                                };
                                (!accepted).then_some(Finding::Spelling)
                            };
                            if let Some(finding) = finding {
                                let issue = Issue {
                                    range: pos..end,
                                    finding,
                                };
                                if !self.dismissed.as_ref().is_some_and(|items| {
                                    let i = items.partition_point(|m| m.range.start < pos);
                                    items.get(i) == Some(&issue)
                                }) {
                                    out.push(issue);
                                }
                            }
                        }
                        previous = Some((bare, end));
                    }
                    pos = end;
                    if bare.len() != word.len() {
                        previous = None;
                        pos += 1;
                    }
                }
            }
            if part.ends_with(['\n', '\r', '\u{2028}', '\u{2029}']) {
                previous = None;
            }
        }
    }
}
