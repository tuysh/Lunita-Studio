//! Private margin notes, independent from formatting, clipboard and snapshots.
//! Character positions follow the same coordinate system as the text rope.
use crate::{Document, Splice};
use std::{ops::Range, sync::Arc};

const MAX_NOTE: usize = 16_384;
const EXCERPT: usize = 180;

#[derive(Clone, Copy, Debug, thiserror::Error)]
pub enum CommentError {
    #[error("Selecciona un fragmento de texto para comentar.")]
    Selection,
    #[error("Escribe un comentario antes de guardar.")]
    Empty,
    #[error("El comentario admite hasta 16 384 caracteres.")]
    Length,
    #[error("No se encontró ese comentario.")]
    Missing,
    #[error("El comentario no pertenece a este documento.")]
    Invalid,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    id: u64,
    range: Option<Range<usize>>,
    excerpt: Arc<str>,
    note: Arc<str>,
    resolved: bool,
}

impl Comment {
    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn range(&self) -> Option<Range<usize>> {
        self.range.clone()
    }
    pub fn excerpt(&self) -> &str {
        &self.excerpt
    }
    pub fn note(&self) -> &str {
        &self.note
    }
    pub fn resolved(&self) -> bool {
        self.resolved
    }
}

type Result<T> = std::result::Result<T, CommentError>;

/// Cheap snapshots of ranges. A note's text is shared across history steps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comments {
    serial: u64,
    notes: Arc<Vec<Comment>>,
}
fn validate(text: &str) -> Result<()> {
    if text.trim().is_empty() {
        return Err(CommentError::Empty);
    }
    if text.chars().take(MAX_NOTE + 1).count() > MAX_NOTE {
        return Err(CommentError::Length);
    }
    Ok(())
}
fn quote(body: &Document, range: Range<usize>) -> Result<Arc<str>> {
    if range.is_empty() || range.end > body.len() {
        return Err(CommentError::Selection);
    }
    let text = body.slice(range.start..range.end.min(range.start.saturating_add(EXCERPT)));
    if text.trim().is_empty() {
        return Err(CommentError::Selection);
    }
    Ok(text.into())
}
impl Comments {
    pub fn all(&self) -> &[Comment] {
        &self.notes
    }
    pub fn get(&self, key: u64) -> Option<&Comment> {
        self.notes
            .binary_search_by_key(&key, Comment::id)
            .ok()
            .map(|i| &self.notes[i])
    }
    pub fn pending(&self) -> usize {
        self.notes.iter().filter(|n| !n.resolved).count()
    }
    pub fn same_version(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.notes, &other.notes)
            || (self.notes.is_empty() && other.notes.is_empty() && self.serial == other.serial)
    }
    fn position(&self, key: u64) -> Result<usize> {
        self.notes
            .binary_search_by_key(&key, Comment::id)
            .map_err(|_| CommentError::Missing)
    }
    fn next(&self) -> Result<u64> {
        if self.serial >= i64::MAX as u64 {
            return Err(CommentError::Invalid);
        }
        Ok(self.serial + 1)
    }
    pub fn add(&mut self, body: &Document, range: Range<usize>, note: &str) -> Result<u64> {
        let excerpt = quote(body, range.clone())?;
        let id = self.next()?;
        self.load(id, Some(range), body.len(), &excerpt, note.trim(), false)?;
        Ok(id)
    }
    /// Restore in ascending local key order. Detached notes have no offsets.
    pub fn load(
        &mut self,
        id: u64,
        range: Option<Range<usize>>,
        len: usize,
        excerpt: &str,
        note: &str,
        resolved: bool,
    ) -> Result<()> {
        if id <= self.serial
            || id > i64::MAX as u64
            || range.as_ref().is_some_and(|r| r.is_empty() || r.end > len)
            || excerpt.trim().is_empty()
            || excerpt.chars().take(EXCERPT + 1).count() > EXCERPT
        {
            return Err(CommentError::Invalid);
        }
        validate(note)?;
        Arc::make_mut(&mut self.notes).push(Comment {
            id,
            range,
            excerpt: excerpt.into(),
            note: note.into(),
            resolved,
        });
        self.serial = id;
        Ok(())
    }
    pub fn edit(&mut self, id: u64, text: &str) -> Result<()> {
        validate(text)?;
        let at = self.position(id)?;
        Arc::make_mut(&mut self.notes)[at].note = text.trim().into();
        Ok(())
    }
    pub fn resolve(&mut self, id: u64, done: bool) -> Result<()> {
        let at = self.position(id)?;
        Arc::make_mut(&mut self.notes)[at].resolved = done;
        Ok(())
    }
    pub fn remove(&mut self, id: u64) -> Result<()> {
        let at = self.position(id)?;
        Arc::make_mut(&mut self.notes).remove(at);
        Ok(())
    }
    /// A new key prevents undoing old prose from restoring a replaced anchor.
    pub fn attach(&mut self, id: u64, body: &Document, range: Range<usize>) -> Result<u64> {
        let at = self.position(id)?;
        let excerpt = quote(body, range.clone())?;
        let id = self.next()?;
        let notes = Arc::make_mut(&mut self.notes);
        let old = notes.remove(at);
        notes.push(Comment {
            id,
            range: Some(range),
            excerpt,
            ..old
        });
        self.serial = id;
        Ok(id)
    }
    pub(crate) fn history_bytes(&self) -> usize {
        std::mem::size_of_val(self.all())
    }
    fn map_ranges(&mut self, mut update: impl FnMut(&Comment) -> Option<Range<usize>>) {
        for i in 0..self.notes.len() {
            let note = &self.notes[i];
            let range = update(note);
            if note.range != range {
                Arc::make_mut(&mut self.notes)[i].range = range;
            }
        }
    }
    pub(crate) fn follow(&mut self, splice: Splice) {
        self.map_ranges(|note| note.range().and_then(|r| splice.follow_range(r)));
    }
    pub(crate) fn detach(&mut self) {
        self.map_ranges(|_| None);
    }
    pub(crate) fn restore_ranges(&mut self, previous: &Self, edit: Splice) {
        // Only anchors travel in time. Editing, deleting and resolving a
        // comment must never be silently undone by Ctrl+Z in the manuscript.
        self.map_ranges(|note| match previous.get(note.id) {
            Some(old) => old.range(),
            None => note.range().and_then(|r| edit.follow_range(r)),
        });
    }
}

/// Translate only the two endpoints per attached passage while the replacement
/// stream walks the old rope once. Space depends on comments, not on matches.
pub(crate) struct Projection {
    points: Vec<(usize, usize, bool)>,
    cursor: usize,
    result: Comments,
    source_tail: usize,
    output_tail: usize,
}
impl Projection {
    pub(crate) fn new(notes: &Comments) -> Self {
        let mut points = Vec::new();
        for (i, n) in notes.all().iter().enumerate() {
            if let Some(range) = n.range() {
                points.push((range.start, i, true));
                points.push((range.end, i, false));
            }
        }
        points.sort_unstable();
        Self {
            points,
            cursor: 0,
            result: notes.clone(),
            source_tail: 0,
            output_tail: 0,
        }
    }
    pub(crate) fn replace(&mut self, source: Range<usize>, output: Range<usize>) {
        while let Some(&(pos, i, left)) = self.points.get(self.cursor) {
            if pos > source.end {
                break;
            }
            let mapped = if pos <= source.start {
                self.output_tail + (pos - self.source_tail)
            } else if pos == source.end || left {
                output.end
            } else {
                output.start
            };
            if mapped != pos
                && let Some(range) = Arc::make_mut(&mut self.result.notes)[i].range.as_mut()
            {
                if left {
                    range.start = mapped;
                } else {
                    range.end = mapped;
                }
            }
            self.cursor += 1;
        }
        self.source_tail = source.end;
        self.output_tail = output.end;
    }
    pub(crate) fn finish(mut self, before: usize, after: usize) -> Comments {
        self.replace(before..before, after..after);
        self.result
            .map_ranges(|note| note.range().filter(|r| !r.is_empty() && r.end <= after));
        self.result
    }
}
