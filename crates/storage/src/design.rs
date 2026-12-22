//! Optional version-one extension. Never follow paths from a manuscript.
use crate::disk;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, codecs::jpeg::JpegEncoder};
use lunita_application::{BookDesign, Failure, Result};
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
    sync::Arc,
};

const MAX_BYTES: usize = 24 * 1024 * 1024;
const MAX_SETTINGS: usize = 128 * 1024;

fn bad_cover() -> Failure {
    Failure::Message("Elige una portada PNG o JPEG válida de hasta 24 MiB y 24 megapíxeles.".into())
}

pub(crate) fn decode(bytes: &[u8], stored: bool) -> Result<DynamicImage> {
    if bytes.len() > MAX_BYTES {
        return Err(bad_cover());
    }
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(disk)?;
    match reader.format() {
        Some(ImageFormat::Jpeg) => (),
        Some(ImageFormat::Png) if !stored => (),
        _ => return Err(bad_cover()),
    }
    let mut decoder = reader.into_decoder().map_err(|_| bad_cover())?;
    let (w, h) = decoder.dimensions();
    let limit = if stored { 3000 } else { 12000 };
    if w.max(h) > limit || w.min(h) == 0 || w * h > 24_000_000 {
        return Err(bad_cover());
    }
    let orientation = decoder.orientation().map_err(|_| bad_cover())?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| bad_cover())?;
    image.apply_orientation(orientation);
    Ok(image)
}

pub(crate) fn load_cover(path: &Path) -> Result<Arc<[u8]>> {
    let file = File::open(path).map_err(disk)?;
    if !file.metadata().map_err(disk)?.is_file() {
        return Err(bad_cover());
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(disk)?;
    let mut image = decode(&bytes, false)?;
    if image.width().max(image.height()) > 3000 {
        image = image.thumbnail(3000, 3000);
    }
    // Flatten alpha onto paper and discard metadata (including GPS).
    let rgb = if image.color().has_alpha() {
        let rgb = image::RgbImage::from_pixel(image.width(), image.height(), image::Rgb([255; 3]));
        let mut paper = DynamicImage::ImageRgb8(rgb);
        image::imageops::overlay(&mut paper, &image, 0, 0);
        paper.into_rgb8()
    } else {
        image.into_rgb8()
    };
    let mut encoded = Vec::new();
    JpegEncoder::new_with_quality(&mut encoded, 93)
        .encode_image(&rgb)
        .map_err(disk)?;
    if encoded.len() > MAX_BYTES {
        return Err(bad_cover());
    }
    Ok(encoded.into())
}

pub(crate) fn read(db: &Connection) -> Result<BookDesign> {
    if !db.table_exists(None, "book_design").map_err(disk)? {
        return Ok(BookDesign::default());
    }
    let row = db
        .query_row(
            "SELECT pages, cover FROM book_design WHERE id=1 AND length(CAST(pages AS BLOB))<=?1
         AND (cover IS NULL OR length(cover)<=?2)",
            params![MAX_SETTINGS, MAX_BYTES],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<Vec<u8>>>(1)?)),
        )
        .optional()
        .map_err(disk)?;
    let Some((json, cover)) = row else {
        return Ok(BookDesign::default());
    };
    Ok(BookDesign {
        pages: serde_json::from_str(&json).unwrap_or_default(),
        cover: cover.map(Arc::from),
    })
}

pub(crate) struct Stored {
    pub design: BookDesign,
    pub miniature: Option<image::RgbImage>,
}

impl Stored {
    pub fn new(design: BookDesign) -> Result<Self> {
        let miniature = design
            .cover
            .as_deref()
            .map(|b| decode(b, true).map(|image| image.thumbnail(256, 256).into_rgb8()))
            .transpose()?;
        Ok(Self { design, miniature })
    }
}

pub(crate) fn save(db: &Connection, design: &BookDesign) -> Result<Stored> {
    crate::output::pdf::validate(&design.pages)?;
    let json = serde_json::to_string(&design.pages).map_err(disk)?;
    if json.len() > MAX_SETTINGS {
        return Err(Failure::Message(
            "Acorta el diseño avanzado a 128 KiB.".into(),
        ));
    }
    let stored = Stored::new(design.clone())?;
    let tx = db.unchecked_transaction().map_err(disk)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS book_design(
        id INTEGER PRIMARY KEY CHECK(id=1), pages TEXT NOT NULL, cover BLOB) STRICT;",
    )
    .map_err(disk)?;
    tx.execute(
        "INSERT INTO book_design(id,pages,cover) VALUES(1,?1,?2)
        ON CONFLICT(id) DO UPDATE SET pages=excluded.pages,cover=excluded.cover
        WHERE pages IS NOT excluded.pages OR cover IS NOT excluded.cover",
        params![json, design.cover.as_deref()],
    )
    .map_err(disk)?;
    tx.commit().map_err(disk)?;
    Ok(stored)
}
