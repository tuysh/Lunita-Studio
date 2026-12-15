//! A read-only project search includes unsaved changes without forcing a write.
//! Use this on the file worker. Text outside the active cache is streamed by ID.
use crate::{Hit, Result, WriteBatch};
use lunita_domain::{Id, Pattern, Project};
use std::collections::BTreeMap;

pub fn search(
    stored: &Project,
    query: &str,
    pending: Option<&WriteBatch>,
    mut read: impl FnMut(Id) -> Result<String>,
) -> Result<Vec<Hit>> {
    let pattern = Pattern::new(query.trim());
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
        let text = match bodies.get(&id) {
            Some(doc) => doc.text(),
            None => read(id)?,
        };
        if let Some(range) = pattern.find(&text) {
            let start = range.start.saturating_sub(34);
            let mut preview = text
                .chars()
                .skip(start)
                .take(105)
                .collect::<String>()
                .replace('\n', " ");
            if start != 0 {
                preview.insert(0, '…');
            }
            hits.push(Hit {
                id,
                preview,
                offset: Some(range.start),
                length: range.len(),
            });
        } else if let Some(field) = [
            &node.title,
            &node.details.synopsis,
            &node.details.notes,
            &node.details.label,
        ]
        .into_iter()
        .find(|s| pattern.find(s).is_some())
        {
            hits.push(Hit {
                id,
                preview: field
                    .chars()
                    .take(105)
                    .collect::<String>()
                    .replace('\n', " "),
                offset: None,
                length: 0,
            });
        }
        if hits.len() >= 100 {
            break;
        }
    }
    Ok(hits)
}
