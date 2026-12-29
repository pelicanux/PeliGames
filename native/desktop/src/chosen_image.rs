//! Reads a picture that the person chose, without trusting its size.
use image::{DynamicImage, ImageFormat, ImageReader};
use std::{
    fs,
    io::{BufRead, Seek},
    path::Path,
};

#[derive(Clone, Copy)]
pub(crate) struct Limits {
    pub megabytes: u64,
    pub side: u32,
}

/// The files that `read` takes, for the dialogs that ask for one.
pub const PATTERNS: [&str; 8] =
    ["*.png", "*.jpg", "*.jpeg", "*.webp", "*.PNG", "*.JPG", "*.JPEG", "*.WEBP"];

pub(crate) fn read(path: &Path, limits: Limits) -> Result<DynamicImage, String> {
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
    if !metadata.is_file() || metadata.len() > limits.megabytes * 1024 * 1024 {
        return Err(format!("Escolha uma imagem de até {} MB.", limits.megabytes));
    }
    let reader = ImageReader::open(path)
        .and_then(ImageReader::with_guessed_format)
        .map_err(|error| error.to_string())?;
    if !matches!(reader.format(), Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)) {
        return Err("Escolha uma imagem PNG, JPEG ou WebP.".into());
    }
    decode(reader, limits.side)
}

pub(crate) fn decode(
    mut reader: ImageReader<impl BufRead + Seek>,
    max_side: u32,
) -> Result<DynamicImage, String> {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(max_side);
    limits.max_image_height = Some(max_side);
    // Four bytes for each point, and what the decoder needs besides them.
    limits.max_alloc = Some((u64::from(max_side).pow(2) * 6).min(400 * 1024 * 1024));
    reader.limits(limits);
    reader.decode().map_err(|error| error.to_string())
}
