//! Make the small texture at build time. Retain the source for HiDPI screens.
//! The application only needs to decode the version used by the current window.
use image::codecs::jpeg::{JpegDecoder, JpegEncoder};
use std::{
    env,
    fs::File,
    io::{BufReader, BufWriter},
    path::PathBuf,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = "assets/nocturno.jpg";
    println!("cargo:rerun-if-changed={source}");
    let decoder = JpegDecoder::new(BufReader::new(File::open(source)?))?;
    let original = image::DynamicImage::from_decoder(decoder)?;
    let small = original.resize(672, 1008, image::imageops::FilterType::Lanczos3);
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("nocturno-small.jpg");
    JpegEncoder::new_with_quality(BufWriter::new(File::create(path)?), 94).encode_image(&small)?;
    Ok(())
}
