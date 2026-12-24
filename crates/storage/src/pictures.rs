//! Import only raster content. Never persist a path or copy the input file.
use crate::disk;
use image::{
    DynamicImage, ImageDecoder, ImageFormat,
    codecs::{
        jpeg::JpegDecoder,
        png::{CompressionType, FilterType, PngDecoder, PngEncoder},
    },
    metadata::Orientation,
};
use lunita_application::{Failure, Result};
use lunita_domain::{Illustration, PictureFormat};
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
};

const INPUT: u64 = 24 * 1024 * 1024;
// Room for 24 million 16-bit RGBA pixels plus PNG overhead.
pub(crate) const STORED: usize = 192 * 1024 * 1024;

fn invalid() -> Failure {
    Failure::Message("Elige un PNG estático o JPEG válido de hasta 24 MiB, 24 megapíxeles y 12 000 píxeles por lado.".into())
}

pub(crate) fn load(path: &Path) -> Result<Illustration> {
    let file = File::open(path).map_err(disk)?;
    if !file.metadata().map_err(disk)?.is_file() {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    file.take(INPUT + 1).read_to_end(&mut bytes).map_err(disk)?;
    if bytes.len() as u64 > INPUT {
        return Err(invalid());
    }
    sanitize(&bytes)
}

fn decoder(bytes: &[u8]) -> Result<(PictureFormat, Box<dyn ImageDecoder + '_>)> {
    let cursor = Cursor::new(bytes);
    let (format, decoder): (_, Box<dyn ImageDecoder>) = match image::guess_format(bytes) {
        Ok(ImageFormat::Jpeg) => (
            PictureFormat::Jpeg,
            Box::new(JpegDecoder::new(cursor).map_err(|_| invalid())?),
        ),
        Ok(ImageFormat::Png) => {
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(12000);
            limits.max_image_height = Some(12000);
            limits.max_alloc = Some(STORED as u64);
            let png = PngDecoder::with_limits(cursor, limits).map_err(|_| invalid())?;
            if png.is_apng().map_err(|_| invalid())? {
                return Err(invalid());
            }
            (PictureFormat::Png, Box::new(png))
        }
        _ => return Err(invalid()),
    };
    let (w, h) = decoder.dimensions();
    if w.max(h) > 12000 || w.min(h) == 0 || w * h > 24_000_000 {
        return Err(invalid());
    }
    Ok((format, decoder))
}

pub(crate) fn stored(bytes: Vec<u8>) -> Result<Illustration> {
    let (format, decoder) = decoder(&bytes).map_err(|_| Failure::Corrupt)?;
    let (w, h) = decoder.dimensions();
    drop(decoder);
    Ok(Illustration::new(bytes, format, w, h))
}

fn sanitize(bytes: &[u8]) -> Result<Illustration> {
    let (format, mut decoder) = decoder(bytes)?;
    let orientation = decoder.orientation().map_err(|_| invalid())?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| invalid())?;
    // Keep JPEG's already compressed coefficients only when the stripped
    // stream decodes identically (even for unusual colour transforms).
    if format == PictureFormat::Jpeg
        && orientation == Orientation::NoTransforms
        && let Some(clean) = jpeg_pixels(bytes)
        && image::load_from_memory_with_format(&clean, ImageFormat::Jpeg)
            .is_ok_and(|decoded| decoded == image)
    {
        return Ok(Illustration::new(
            clean,
            format,
            image.width(),
            image.height(),
        ));
    }
    image.apply_orientation(orientation);
    let mut data = Vec::new();
    let png = PngEncoder::new_with_quality(&mut data, CompressionType::Best, FilterType::Adaptive);
    image.write_with_encoder(png).map_err(disk)?;
    if data.len() > STORED {
        return Err(invalid());
    }
    Ok(Illustration::new(
        data,
        PictureFormat::Png,
        image.width(),
        image.height(),
    ))
}

// Copy only structural markers and compressed scans, including progressive
// JPEGs. Drop APPn (EXIF, IPTC, XMP, thumbnails), COM and anything after EOI.
// Unrecognized structures take the lossless PNG path instead.
fn jpeg_pixels(src: &[u8]) -> Option<Vec<u8>> {
    let mut data = src.strip_prefix(&[0xff, 0xd8])?;
    let mut out = vec![0xff, 0xd8];
    loop {
        data = data.strip_prefix(&[0xff])?;
        while data.first() == Some(&0xff) {
            data = &data[1..];
        }
        let (&marker, rest) = data.split_first()?;
        if marker == 0xd9 {
            out.extend([0xff, marker]);
            return Some(out);
        }
        let size = u16::from_be_bytes(rest.get(..2)?.try_into().ok()?) as usize;
        if size < 2 {
            return None;
        }
        let (segment, rest) = rest.split_at_checked(size)?;
        data = rest;
        match marker {
            0xe0..=0xef | 0xfe => continue,
            0xc0..=0xc2 | 0xc4 | 0xda | 0xdb | 0xdd => {
                out.extend([0xff, marker]);
                out.extend(segment);
            }
            _ => return None,
        }
        if marker == 0xda {
            let mut i = 0;
            while let Some(&b) = data.get(i) {
                if b != 0xff {
                    i += 1;
                } else if matches!(*data.get(i + 1)?, 0 | 0xd0..=0xd7) {
                    i += 2;
                } else {
                    break;
                }
            }
            out.extend(&data[..i]);
            data = &data[i..];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_pixels_alpha_and_precision_survive_without_text_chunks() {
        let mut input = vec![];
        {
            let mut encoder = png::Encoder::new(&mut input, 64, 32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Sixteen);
            encoder.set_compression(png::Compression::NoCompression);
            encoder
                .add_text_chunk("Author".into(), "dato privado".into())
                .unwrap();
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&[1, 2, 3, 4, 5, 6, 7, 8].repeat(64 * 32))
                .unwrap();
        }
        let picture = sanitize(&input).unwrap();
        assert_eq!(
            image::load_from_memory(&input).unwrap(),
            image::load_from_memory(picture.bytes()).unwrap()
        );
        assert!(!picture.bytes().windows(4).any(|w| w == b"tEXt"));
        assert!(picture.bytes().len() < input.len());
    }

    #[test]
    fn jpeg_strips_exif_comments_and_trailer_and_applies_orientation() {
        let pixels =
            image::RgbImage::from_fn(21, 13, |x, y| image::Rgb([x as u8 * 10, y as u8 * 10, 0]));
        let mut jpeg = vec![];
        image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
            .encode_image(&pixels)
            .unwrap();
        let original = image::load_from_memory(&jpeg).unwrap();
        for orientation in [1, 6] {
            let mut input = vec![0xff, 0xd8, 0xff, 0xe1, 0, 34];
            input.extend(b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0");
            input.extend([orientation, 0, 0, 0, 0, 0, 0, 0]);
            input.extend(b"\xff\xfe\0\x09private");
            input.extend(&jpeg[2..]);
            input.extend(b"private");
            let clean = sanitize(&input).unwrap();
            assert!(!clean.bytes().windows(7).any(|w| w == b"private"));
            assert!(!clean.bytes().windows(4).any(|w| w == b"Exif"));
            let decoded = image::load_from_memory(clean.bytes()).unwrap();
            if orientation == 1 {
                assert_eq!(clean.format, PictureFormat::Jpeg);
                assert_eq!(decoded, original);
                assert!(clean.bytes().len() < input.len());
            } else {
                assert_eq!(clean.format, PictureFormat::Png);
                assert_eq!(decoded, original.rotate90());
            }
        }
    }

    #[test]
    fn rejects_invalid_animated_and_oversized_input() {
        assert!(sanitize(b"<svg/>").is_err());
        assert!(sanitize(b"\xff\xd8\xff\xe0").is_err());
        for (w, h) in [(1, 1), (12001, 1), (6000, 5000)] {
            let mut input = vec![];
            let mut encoder = png::Encoder::new(&mut input, w, h);
            if w == 1 {
                encoder.set_animated(2, 0).unwrap();
            }
            let mut writer = encoder.write_header().unwrap();
            if w == 1 {
                for _ in 0..2 {
                    writer.write_image_data(&[0]).unwrap();
                }
            }
            drop(writer);
            assert!(sanitize(&input).is_err());
        }
    }
}
