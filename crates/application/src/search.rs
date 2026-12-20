//! A read-only project search includes unsaved changes without forcing a write.
//! Use this on the file worker. Text outside the active cache is streamed by ID.
use crate::{Hit, Result, WriteBatch};
use lunita_domain::{Id, Project, Query};
use std::collections::BTreeMap;

pub fn search(
    stored: &Project,
    pattern: &Query,
    pending: Option<&WriteBatch>,
    mut find_stored: impl FnMut(Id, &Query) -> Result<Option<Hit>>,
) -> Result<Vec<Hit>> {
    if pattern.is_empty() {
        return Ok(vec![]);
    }
    let mut changed = BTreeMap::new();
    let mut bodies = BTreeMap::new();
    if let Some(batch) = pending {
        changed.extend(batch.nodes.iter().map(|n| (n.id, n)));
        bodies.extend(batch.bodies.iter().map(|(id, b)| (*id, b)));
    }
    let mut stack = vec![Id::RESEARCH, Id::MANUSCRIPT];
    let mut hits = vec![];
    while let Some(id) = stack.pop() {
        let Some(node) = changed.get(&id).copied().or_else(|| stored.node(id)) else {
            continue;
        };
        stack.extend(node.children.iter().rev().copied());
        let hit = match bodies.get(&id) {
            Some(doc) => match pattern {
                Query::Literal(literal) => doc
                    .matches(literal)
                    .next()
                    .map(|r| Hit::in_scene(id, doc, r)),
                Query::Expression { .. } => Hit::find_in_body(id, &doc.text(), pattern),
            },
            None => find_stored(id, pattern)?,
        };
        if let Some(hit) = hit {
            hits.push(hit);
        } else if let Some((field, range)) = [
            &node.title,
            &node.details.synopsis,
            &node.details.notes,
            &node.details.label,
        ]
        .into_iter()
        .find_map(|s| pattern.find(s).map(|r| (s, r)))
        {
            hits.push(Hit::in_text(id, field, range, false));
        }
        if hits.len() >= 100 {
            break;
        }
    }
    Ok(hits)
}

impl Hit {
    /// Search while the storage adapter still owns the row. Only the
    /// preview needs to survive the next database read.
    pub fn find_in_body(id: Id, text: &str, query: &Query) -> Option<Self> {
        query
            .find(text)
            .map(|range| Self::in_text(id, text, range, true))
    }

    pub fn in_scene(id: Id, doc: &lunita_domain::Document, range: std::ops::Range<usize>) -> Self {
        let start = range.start.saturating_sub(32);
        let text = doc.slice(start..(start + 112).min(doc.len()));
        Self::excerpt(id, text, start, range, true)
    }

    fn in_text(id: Id, text: &str, range: std::ops::Range<usize>, body: bool) -> Self {
        let start = range.start.saturating_sub(32);
        let part = text.chars().skip(start).take(112).collect();
        Self::excerpt(id, part, start, range, body)
    }

    fn excerpt(
        id: Id,
        part: String,
        start: usize,
        range: std::ops::Range<usize>,
        body: bool,
    ) -> Self {
        let mut preview = part.replace('\n', " ");
        if start > 0 {
            preview.insert(0, '…');
        }
        let first = range.start - start + usize::from(start > 0);
        let byte = |n| {
            preview
                .char_indices()
                .nth(n)
                .map_or(preview.len(), |(at, _)| at)
        };
        let highlight = Some(byte(first)..byte(first + range.len()));
        Self {
            id,
            preview,
            highlight,
            offset: body.then_some(range.start),
            length: if body { range.len() } else { 0 },
        }
    }
}
