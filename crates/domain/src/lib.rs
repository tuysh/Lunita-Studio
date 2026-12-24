//! Editing and manuscript rules. No GUI runtime, serialization or file system.
mod comments;
pub use comments::{Comment, CommentError, Comments};
mod document;
mod draft;
mod find;
pub use find::{Pattern, Query, SearchOptions};

pub use document::{
    Document, Illustration, InvalidSpan, Mark, OBJECT, PassageChange, PictureAlignment,
    PictureFormat, PictureLayout, ReplaceError, Replacement, Replacements, Span, Style,
    TextChanges,
};
pub use draft::{Draft, Selection, Splice};

mod progress;
pub use progress::{Day, Progress};
mod atlas;
pub use atlas::{Category, Profile};
mod vocabulary;
pub use vocabulary::{Vocabulary, WordError, normalized};
mod project;
pub use project::{Details, Id, Kind, Location, Node, Project, SectionTotals, Status, TreeError};
mod template;
pub use template::Template;
