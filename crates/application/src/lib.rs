//! Input use cases and output ports. There is no GPUI or SQLite dependency here.
mod autosave;
mod backups;
pub use autosave::Autosave;
pub use backups::{AUTOMATIC_LIMIT, Backup, BackupKind, BackupSchedule, Catalog};
mod plain;
pub use plain::normalize_newlines;
mod ports;
mod workspace;

pub use ports::*;
pub use workspace::{Load, PurgeCounts, SaveState, Workspace};

mod design;
pub use design::{BookDesign, Pages, Paper, RunningText};
mod edition;
pub use edition::{Edition, Section};
mod search;
pub use search::search;

mod review;
pub use review::{ReviewScope, ReviewSection};
mod proofreading;
pub use proofreading::{Finding, Issue, Proofreader};

mod sprint;
pub use sprint::{Phase, Sprint, SprintReport};
