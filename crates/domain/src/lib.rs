//! Editing and manuscript rules. No GUI runtime, serialization or file system.
mod document;
mod draft;
mod find;
pub use find::Pattern;

pub use document::{Document, InvalidSpan, Mark, PassageChange, Span, Style, TextChanges};
pub use draft::{Draft, Selection, Splice};

mod project;
pub use project::{Details, Id, Kind, Location, Node, Project, SectionTotals, Status, TreeError};
mod template;
pub use template::Template;
