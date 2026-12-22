//! Read-only import. The destination is always a new, independently validated file.
use super::{disk, library::initial};
use lunita_application::{Failure, Result, WriteBatch};
use lunita_domain::{Document, Id, Kind, Project};
use std::{collections::BTreeMap, fs, path::Path};

pub(crate) fn read(source: &Path) -> Result<WriteBatch> {
    let ext = source.extension().ok_or(Failure::Foreign)?;
    let body = if ext.eq_ignore_ascii_case("rtf") {
        super::rtf::read(&fs::read(source).map_err(disk)?)?
    } else if ext.eq_ignore_ascii_case("txt") {
        let text = fs::read_to_string(source).map_err(disk)?;
        let text = lunita_application::normalize_newlines(text);
        Document::from(text.trim_start_matches('\u{feff}'))
    } else {
        return Err(Failure::Foreign);
    };
    let title = source
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Manuscrito");
    let mut project = Project::new(title)?;
    let active = project.add(Id::MANUSCRIPT, Kind::Text, title)?;
    initial(project, active, BTreeMap::from([(active, body)]))
}
