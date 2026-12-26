//! Local launcher icon import and persistence.
use crate::{DesktopServices, paths::layout};
use image::{ImageFormat, ImageReader, RgbaImage, codecs::png::PngEncoder, imageops::FilterType};
use std::{fs, io::BufWriter, path::Path};

const ICON_SIZE: u32 = 128;

pub fn prepare(path: &Path) -> Result<RgbaImage, String> {
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
    if !metadata.is_file() || metadata.len() > 12 * 1024 * 1024 {
        return Err("Escolha uma imagem de até 12 MB.".into());
    }
    let reader = ImageReader::open(path)
        .and_then(ImageReader::with_guessed_format)
        .map_err(|error| error.to_string())?;
    if !matches!(
        reader.format(),
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
    ) {
        return Err("Escolha uma imagem PNG, JPEG ou WebP.".into());
    }
    let image = decode(reader, 4096)?;
    Ok(image
        .resize(ICON_SIZE, ICON_SIZE, FilterType::Lanczos3)
        .into_rgba8())
}

fn decode(
    mut reader: ImageReader<impl std::io::BufRead + std::io::Seek>,
    max_side: u32,
) -> Result<image::DynamicImage, String> {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(max_side);
    limits.max_image_height = Some(max_side);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().map_err(|error| error.to_string())
}

impl DesktopServices {
    pub fn load_dock_launcher_icon(&self) -> Option<RgbaImage> {
        let path = layout::join(self.root(), layout::DOCK_LAUNCHER_ICON);
        let file = fs::File::open(path).ok()?;
        if !file
            .metadata()
            .is_ok_and(|metadata| metadata.is_file() && metadata.len() <= 128 * 1024)
        {
            return None;
        }
        let reader = ImageReader::with_format(std::io::BufReader::new(file), ImageFormat::Png);
        decode(reader, ICON_SIZE)
            .ok()
            .map(image::DynamicImage::into_rgba8)
    }

    pub fn save_dock_launcher_icon(&self, image: &RgbaImage) -> Result<(), String> {
        let path = layout::join(self.root(), layout::DOCK_LAUNCHER_ICON);
        let parent = path
            .parent()
            .ok_or("Pasta dos ícones da dock indisponível.")?;
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        let mut staged = tempfile::Builder::new()
            .prefix(".launcher-icon-")
            .tempfile_in(parent)
            .map_err(|error| error.to_string())?;
        let mut writer = BufWriter::new(staged.as_file_mut());
        image
            .write_with_encoder(PngEncoder::new(&mut writer))
            .map_err(|error| error.to_string())?;
        use std::io::Write;
        writer.flush().map_err(|error| error.to_string())?;
        drop(writer);
        staged
            .as_file()
            .sync_all()
            .map_err(|error| error.to_string())?;
        staged
            .persist(path)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}
