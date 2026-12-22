//! Portable book design. The byline and destination stay in the session.
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BookDesign {
    /// A self-contained JPEG, without source path or EXIF data.
    pub cover: Option<Arc<[u8]>>,
    pub pages: Pages,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Paper {
    A5,
    A4,
    Letter,
    Trade,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunningText {
    None,
    Title,
    Author,
    Section,
    Number,
    TitleNumber,
    AuthorNumber,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pages {
    pub paper: Paper,
    pub family: String,
    pub points: u8,
    pub leading_percent: u16,
    pub margin_mm: u8,
    pub paragraph_gap: u8,
    pub indent: bool,
    pub justify: bool,
    pub header: RunningText,
    pub footer: RunningText,
    pub css: String,
    pub introduction: String,
}

impl Default for Pages {
    fn default() -> Self {
        Self {
            paper: Paper::A5,
            family: "Serif".into(),
            points: 11,
            leading_percent: 145,
            margin_mm: 18,
            paragraph_gap: 0,
            indent: true,
            justify: true,
            header: RunningText::Title,
            footer: RunningText::Number,
            css: String::new(),
            introduction: String::new(),
        }
    }
}
