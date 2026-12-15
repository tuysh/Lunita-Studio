//! Version 1 wire types. Domain structs do not depend on Serde.
use lunita_application::{Failure, Result};
use lunita_domain::{Document, Id, Kind, Location, Node, Span, Status, Style};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Record {
    parent: Option<u64>,
    children: Vec<u64>,
    folder: bool,
    title: String,
    original: Option<(u64, usize)>,
    status: u8,
    label: String,
    synopsis: String,
    notes: String,
    goal: u32,
    compile: bool,
    words: usize,
    characters: usize,
}

pub(crate) fn encode(n: &Node) -> Result<String> {
    let d = &n.details;
    let record = Record {
        parent: n.parent.map(Id::get),
        children: n.children.iter().map(|i| i.get()).collect(),
        folder: n.is_folder(),
        title: n.title.clone(),
        original: n.original.map(|l| (l.parent.get(), l.index)),
        status: match d.status {
            Status::Idea => 0,
            Status::Draft => 1,
            Status::Review => 2,
            Status::Finished => 3,
        },
        label: d.label.clone(),
        synopsis: d.synopsis.clone(),
        notes: d.notes.clone(),
        goal: d.goal,
        compile: d.compile,
        words: n.words,
        characters: n.characters,
    };
    serde_json::to_string(&record).map_err(super::disk)
}

pub(crate) fn decode(id: Id, record: &str) -> Result<Node> {
    let record: Record = serde_json::from_str(record).map_err(|_| Failure::Corrupt)?;
    let kind = if record.folder {
        Kind::Folder
    } else {
        Kind::Text
    };
    let mut node = Node::new(id, record.parent.map(Id::new), kind, record.title);
    node.children = record.children.into_iter().map(Id::new).collect();
    node.original = record.original.map(|(id, index)| Location {
        parent: Id::new(id),
        index,
    });
    node.words = record.words;
    node.characters = record.characters;
    node.details.status = match record.status {
        0 => Status::Idea,
        1 => Status::Draft,
        2 => Status::Review,
        3 => Status::Finished,
        _ => return Err(Failure::Corrupt),
    };
    node.details.label = record.label;
    node.details.synopsis = record.synopsis;
    node.details.notes = record.notes;
    node.details.goal = record.goal;
    node.details.compile = record.compile;
    Ok(node)
}

pub(crate) fn marks(body: &Document) -> Result<String> {
    let spans: Vec<_> = body
        .spans()
        .iter()
        .map(|s| (s.range().start, s.range().end, s.style().bits()))
        .collect();
    serde_json::to_string(&spans).map_err(super::disk)
}

pub(crate) fn document(text: &str, marks: &str) -> Result<Document> {
    let data: Vec<(usize, usize, u8)> =
        serde_json::from_str(marks).map_err(|_| Failure::Corrupt)?;
    let mut spans = Vec::with_capacity(data.len());
    for (start, end, bits) in data {
        spans.push(Span::new(
            start..end,
            Style::from_bits(bits).map_err(|_| Failure::Corrupt)?,
        ));
    }
    Document::from_parts(text, spans).map_err(|_| Failure::Corrupt)
}
