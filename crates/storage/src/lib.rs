//! Adapters for the portable .lun file and per-user preferences.
mod backups;
mod design;
mod pictures;
mod thumbnails;
pub use thumbnails::thumbnail;
mod docx;
mod import;
mod library;
mod output;
mod paths;
mod rtf;
mod sample;
mod scrivener;
mod sqlite;
mod wire;

pub use library::LocalLibrary;
use lunita_application::Failure;

fn disk(err: impl std::fmt::Display) -> Failure {
    Failure::Message(format!("No se pudo completar la operación. {err}"))
}
