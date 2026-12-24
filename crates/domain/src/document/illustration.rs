//! An illustration occupies one Unicode object replacement character. A
//! literal U+FFFC in imported text has no attachment and remains ordinary text.
use super::{Document, InvalidSpan};
use sha2::{Digest, Sha256};
use std::{ops::Range, sync::Arc};

pub const OBJECT: char = '\u{fffc}';

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PictureFormat {
    Png,
    Jpeg,
}

impl PictureFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }
    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PictureAlignment {
    Left,
    #[default]
    Center,
    Right,
}

impl PictureAlignment {
    /// Offset in the space remaining after fitting the image.
    pub fn offset(self, space: f64) -> f64 {
        match self {
            Self::Left => 0.,
            Self::Center => space * 0.5,
            Self::Right => space,
        }
    }
}

/// A percentage of the text column. None keeps the native, auto-fit size.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PictureLayout {
    pub alignment: PictureAlignment,
    width: Option<u8>,
}

impl PictureLayout {
    pub fn width(self) -> Option<u8> {
        self.width
    }
    pub fn with_width(self, percent: Option<u8>) -> Self {
        Self {
            width: percent.map(|v| v.clamp(1, 100)),
            ..self
        }
    }
}

/// Sanitized, portable bytes. Editing, history and snapshots share the payload.
#[derive(Clone, Debug)]
pub struct Illustration {
    key: [u8; 32],
    bytes: Arc<Vec<u8>>,
    pub layout: PictureLayout,
    pub format: PictureFormat,
    pub width: u32,
    pub height: u32,
}

impl Illustration {
    pub fn new(bytes: Vec<u8>, format: PictureFormat, width: u32, height: u32) -> Self {
        Self {
            layout: PictureLayout::default(),
            key: Sha256::digest(&bytes).into(),
            bytes: Arc::new(bytes),
            format,
            width,
            height,
        }
    }
    /// Use one scale factor for both dimensions, even on a short printed page.
    pub fn fitted_size(&self, column: f64, max_height: f64, native_scale: f64) -> (f64, f64) {
        let (w, h) = (f64::from(self.width), f64::from(self.height));
        let target = match self.layout.width() {
            Some(percent) => column * f64::from(percent) / 100.,
            None => (w * native_scale).min(column),
        };
        let scale = (target / w).min(max_height / h);
        (w * scale, h * scale)
    }
    pub fn key(&self) -> &[u8; 32] {
        &self.key
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}
impl PartialEq for Illustration {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.layout == other.layout
    }
}
impl Eq for Illustration {}
impl Document {
    pub fn pictures(&self) -> &std::collections::BTreeMap<usize, Illustration> {
        &self.pictures
    }

    pub fn attach(&mut self, at: usize, image: Illustration) -> Result<(), InvalidSpan> {
        if self.char_at(at) != Some(OBJECT) || self.pictures.contains_key(&at) {
            return Err(InvalidSpan);
        }
        Arc::make_mut(&mut self.pictures).insert(at, image);
        Ok(())
    }

    pub(crate) fn set_picture_layout(&mut self, at: usize, layout: PictureLayout) {
        Arc::make_mut(&mut self.pictures)
            .get_mut(&at)
            .expect("selected picture")
            .layout = layout;
    }

    pub(crate) fn picture_bytes(&self, range: Range<usize>) -> usize {
        self.pictures.range(range).map(|(_, p)| p.bytes.len()).sum()
    }

    pub(super) fn splice_pictures(&mut self, range: Range<usize>, len: usize) {
        if self.pictures.range(range.start..).next().is_none() {
            return;
        }
        let pictures = Arc::make_mut(&mut self.pictures);
        let tail = pictures.split_off(&range.end);
        pictures.split_off(&range.start);
        pictures.extend(
            tail.into_iter()
                .map(|(pos, img)| (range.start + len + (pos - range.end), img)),
        );
    }
}
