//! Editing and manuscript rules. No GUI runtime, serialization or file system.
mod document;
mod draft;

pub use document::{Document, InvalidSpan, Mark, Span, Style};
pub use draft::{Draft, Selection};

mod project;
pub use project::{Details, Id, Kind, Location, Node, Project, Status, TreeError};
