//! Read-only comparison. Both sides use the same scalar offsets as the editor.
//! Empty ranges anchor an insertion or deletion in the opposite version.
use super::Document;
use similar::{Algorithm, DiffTag, capture_diff_slices_deadline};
use std::{
    ops::Range,
    time::{Duration, Instant},
};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassageChange {
    pub current: Range<usize>,
    pub snapshot: Range<usize>,
}

#[derive(Debug, Default)]
pub struct TextChanges {
    pub passages: Vec<PassageChange>,
    /// We marked a whole revised passage rather than comparing all its words.
    pub grouped: bool,
}

// Bound both the copied text and Myers' working vectors. An edit near the end
// of a book still gets word-level highlights after its common edges are skipped.
const MAX_CHARS: usize = 65_536;
const MAX_TOKENS: usize = 24_576;

struct Words<'a> {
    parts: Vec<&'a str>,
    offsets: Vec<usize>,
}

impl<'a> Words<'a> {
    fn new(text: &'a str, origin: usize) -> Option<Self> {
        let mut parts = Vec::new();
        let mut offsets = vec![origin];
        let mut end = origin;
        for part in text.split_word_bounds() {
            if parts.len() == MAX_TOKENS {
                return None;
            }
            end += part.chars().count();
            parts.push(part);
            offsets.push(end);
        }
        Some(Self { parts, offsets })
    }
    fn range(&self, words: Range<usize>) -> Range<usize> {
        self.offsets[words.start]..self.offsets[words.end]
    }
}

impl Document {
    pub fn changes_since(&self, snapshot: &Self) -> TextChanges {
        let Some(area) = self.changed_area(snapshot) else {
            // Two revisions can have identical text and different figures.
            let mut offsets: Vec<_> = self
                .pictures
                .keys()
                .chain(snapshot.pictures.keys())
                .copied()
                .collect();
            offsets.sort_unstable();
            offsets.dedup();
            let passages = offsets
                .into_iter()
                .filter(|at| self.pictures.get(at) != snapshot.pictures.get(at))
                .map(|at| PassageChange {
                    current: at..at + 1,
                    snapshot: at..at + 1,
                })
                .collect();
            return TextChanges {
                passages,
                grouped: false,
            };
        };
        let grouped = || TextChanges {
            passages: vec![area.clone()],
            grouped: true,
        };
        if area.current.is_empty() || area.snapshot.is_empty() {
            return TextChanges {
                passages: vec![area],
                grouped: false,
            };
        }
        if area.current.len().max(area.snapshot.len()) > MAX_CHARS {
            return grouped();
        }
        let current = self.slice(area.current.clone());
        let previous = snapshot.slice(area.snapshot.clone());
        let (Some(new), Some(old)) = (
            Words::new(&current, area.current.start),
            Words::new(&previous, area.snapshot.start),
        ) else {
            return grouped();
        };
        // Completely unrelated drafts can make a shortest edit script quadratic.
        let deadline = Instant::now() + Duration::from_millis(80);
        let ops =
            capture_diff_slices_deadline(Algorithm::Myers, &old.parts, &new.parts, Some(deadline));
        // A compacted insertion or deletion can point to either side of
        // adjoining equal tokens. Advance both cursors by the consumed lengths
        // so empty ranges always anchor at the same position as the prose.
        let (mut previous_pos, mut current_pos) = (0, 0);
        let mut passages: Vec<PassageChange> = Vec::new();
        for op in ops {
            let (tag, before, after) = op.as_tag_tuple();
            let current = new.range(current_pos..current_pos + after.len());
            let snapshot = old.range(previous_pos..previous_pos + before.len());
            current_pos += after.len();
            previous_pos += before.len();
            if tag == DiffTag::Equal {
                continue;
            }
            // A rewritten phrase is one stop even when the spaces between its
            // words still match. Keep separate paragraphs independent.
            if let Some(last) = passages.last_mut()
                && self
                    .rope
                    .slice(last.current.end..current.start)
                    .chars()
                    .all(|c| c.is_whitespace() && c != '\n')
            {
                last.current.end = current.end;
                last.snapshot.end = snapshot.end;
            } else {
                passages.push(PassageChange { current, snapshot });
            }
        }
        TextChanges {
            passages,
            grouped: Instant::now() >= deadline,
        }
    }

    /// Never flatten a long shared prefix or suffix. Keep a whole token of
    /// context at both edges so a correction to a suffix marks the whole word.
    fn changed_area(&self, old: &Self) -> Option<PassageChange> {
        if self.rope.is_instance(&old.rope) {
            return None;
        }
        let shared = self.len().min(old.len());
        let prefix = self
            .chunks()
            .flat_map(str::chars)
            .zip(old.chunks().flat_map(str::chars))
            .take_while(|(a, b)| a == b)
            .count();
        if prefix == self.len() && prefix == old.len() {
            return None;
        }
        fn backwards(doc: &Document) -> impl Iterator<Item = char> + '_ {
            doc.rope
                .chunks_at_char(doc.len())
                .0
                .reversed()
                .flat_map(|s| s.chars().rev())
        }
        let suffix = backwards(self)
            .zip(backwards(old))
            .take(shared - prefix)
            .take_while(|(a, b)| a == b)
            .count();
        // Expand only edges inside a word or grapheme. A long pure paste
        // should leave the unchanged neighbour unmarked on both sides.
        let left = |doc: &Self| {
            if prefix == 0 || prefix == doc.len() {
                prefix
            } else {
                doc.word_at(prefix).start
            }
        };
        let start = left(self).min(left(old));
        let end = |doc: &Self| {
            let at = doc.len() - suffix;
            if at == 0 || suffix == 0 {
                at
            } else {
                doc.word_at(at - 1).end
            }
        };
        let tail = (self.len() - end(self)).min(old.len() - end(old));
        Some(PassageChange {
            current: start..self.len() - tail,
            snapshot: start..old.len() - tail,
        })
    }
}
