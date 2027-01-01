//! The pictures that the person puts behind the launcher.
use crate::{DesktopServices, chosen_image, paths::layout};
use image::{DynamicImage, codecs::jpeg::JpegEncoder, imageops::FilterType};
use std::{
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

const LIMITS: chosen_image::Limits = chosen_image::Limits { megabytes: 40, side: 8192 };
/// More than this is not seen behind a veil.
const SIZE: (u32, u32) = (2560, 1440);
const QUALITY: u8 = 90;

/// Reads a chosen file as it will be kept. Slow: not for the thread of the interface.
pub fn prepare(path: &Path) -> Result<DynamicImage, String> {
    let picture = chosen_image::read(path, LIMITS)?;
    let picture = if picture.width() > SIZE.0 || picture.height() > SIZE.1 {
        picture.resize(SIZE.0, SIZE.1, FilterType::Lanczos3)
    } else {
        picture
    };
    Ok(picture.into_rgb8().into())
}

/// What a picture is behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    FullScreen,
    Window,
}

impl Place {
    fn file(self) -> &'static str {
        match self {
            Self::FullScreen => layout::FULL_SCREEN_PICTURE,
            Self::Window => layout::WINDOW_PICTURE,
        }
    }
}

impl DesktopServices {
    /// The kept picture, if there is one.
    pub fn kept_picture(&self, place: Place) -> Option<PathBuf> {
        let path = layout::join(self.root(), place.file());
        path.is_file().then_some(path)
    }

    pub fn keep_picture(&self, place: Place, picture: &DynamicImage) -> Result<PathBuf, String> {
        let text = |error: std::io::Error| error.to_string();
        let path = layout::join(self.root(), place.file());
        let parent = path.parent().ok_or("Pasta do plano de fundo indisponível.")?;
        fs::create_dir_all(parent).map_err(text)?;
        let mut staged =
            tempfile::Builder::new().prefix(".background-").tempfile_in(parent).map_err(text)?;
        let mut writer = BufWriter::new(staged.as_file_mut());
        picture
            .write_with_encoder(JpegEncoder::new_with_quality(&mut writer, QUALITY))
            .map_err(|error| error.to_string())?;
        writer.flush().map_err(text)?;
        drop(writer);
        staged.as_file().sync_all().map_err(text)?;
        staged.persist(&path).map_err(|error| error.to_string())?;
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::prepare;
    use image::{GenericImageView, RgbaImage};

    #[test]
    fn a_big_picture_is_kept_smaller_and_another_file_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.png");
        RgbaImage::new(5000, 1000).save(&path).unwrap();
        assert_eq!(prepare(&path).unwrap().dimensions(), (2560, 512));
        let text = folder.path().join("b.png");
        std::fs::write(&text, "text").unwrap();
        assert!(prepare(&text).is_err());
    }
}
