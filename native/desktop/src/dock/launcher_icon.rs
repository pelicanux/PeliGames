//! Local launcher icon import and persistence.
use crate::{DesktopServices, chosen_image, paths::layout};
use image::{ImageFormat, ImageReader, RgbaImage, codecs::png::PngEncoder, imageops::FilterType};
use std::{fs, io::BufWriter, path::Path};

const ICON_SIZE: u32 = 128;
const LIMITS: chosen_image::Limits = chosen_image::Limits { megabytes: 12, side: 4096 };

pub fn prepare(path: &Path) -> Result<RgbaImage, String> {
    let image = chosen_image::read(path, LIMITS)?;
    Ok(image
        .resize(ICON_SIZE, ICON_SIZE, FilterType::Lanczos3)
        .into_rgba8())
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
        chosen_image::decode(reader, ICON_SIZE)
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
