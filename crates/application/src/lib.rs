//! Input use cases and output ports. There is no GPUI or SQLite dependency here.
mod autosave;
pub use autosave::Autosave;
mod plain;
pub use plain::normalize_newlines;
mod ports;
mod workspace;

pub use ports::*;
pub use workspace::{Load, SaveState, Workspace};

mod edition;
pub use edition::{Edition, Section};
mod search;
pub use search::search;

mod review;
pub use review::{ReviewScope, ReviewSection};
mod proofreading;
pub use proofreading::{Finding, Issue, Proofreader};
