//! Freedesktop large thumbnails for portable installs without a registered
//! helper. Missing cache access must never prevent a manuscript save.
use crate::{design, disk, sqlite};
use image::{ImageFormat, RgbImage};
use lunita_application::{Failure, Result};
use pangocairo::glib;
use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};
use tempfile::NamedTempFile;

fn cache() -> Option<PathBuf> {
    if std::env::var_os("FLATPAK_ID").is_some() {
        // Do not broaden Flatpak permissions. Use a host cache only if granted.
        let base = std::env::var_os("HOST_XDG_CACHE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| dirs::home_dir().map(|p| p.join(".cache")))?;
        let dir = base.join("thumbnails");
        return dir.is_dir().then_some(dir);
    }
    dirs::cache_dir().map(|p| p.join("thumbnails"))
}

pub(crate) fn update(source: &Path, image: Option<&RgbImage>) {
    if let Some(cache) = cache() {
        let _ = write(&cache, source, image);
    }
}

fn write(cache: &Path, source: &Path, image: Option<&RgbImage>) -> Result<()> {
    let source = source.canonicalize().map_err(disk)?;
    let uri = glib::filename_to_uri(&source, None).map_err(disk)?;
    let key = glib::compute_checksum_for_string(glib::ChecksumType::Md5, uri.as_str())
        .ok_or(Failure::Foreign)?;
    let dir = cache.join("large");
    let path = dir.join(format!("{key}.png"));
    let Some(image) = image else {
        let _ = fs::remove_file(path);
        return Ok(());
    };
    let metadata = source.metadata().map_err(disk)?;
    let stamp = metadata
        .modified()
        .map_err(disk)?
        .duration_since(UNIX_EPOCH)
        .map_err(disk)?
        .as_secs();
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.recursive(true).create(&dir).map_err(disk)?;
    let mut temp = NamedTempFile::new_in(dir).map_err(disk)?;
    let mut png = png::Encoder::new(temp.as_file_mut(), image.width(), image.height());
    png.set_color(png::ColorType::Rgb);
    png.set_compression(png::Compression::Fastest);
    for (key, value) in [
        ("Thumb::URI", uri.to_string()),
        ("Thumb::MTime", stamp.to_string()),
        ("Thumb::Size", metadata.len().to_string()),
    ] {
        png.add_text_chunk(key.into(), value).map_err(disk)?;
    }
    let mut writer = png.write_header().map_err(disk)?;
    writer.write_image_data(image).map_err(disk)?;
    writer.finish().map_err(disk)?;
    temp.persist(path).map_err(disk)?;
    Ok(())
}

/// Freedesktop thumbnailer. Read-only, independent of the editor's project lock.
pub fn thumbnail(source: &Path, output: &Path, size: u32) -> Result<()> {
    let db = sqlite::connection(source, false)?;
    sqlite::verify(&db)?;
    let cover = design::read(&db)?
        .cover
        .ok_or_else(|| Failure::Message("Historia sin portada.".into()))?;
    let size = size.clamp(1, 1024);
    let image = design::decode(&cover, true)?.thumbnail(size, size);
    // Some thumbnail managers supply an empty output file.
    if output.try_exists().map_err(disk)? && output.symlink_metadata().map_err(disk)?.len() != 0 {
        return Err(Failure::Exists);
    }
    image
        .save_with_format(output, ImageFormat::Png)
        .map_err(disk)
}
