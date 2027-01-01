//! The pictures that the person puts behind the launcher.
use crate::{DesktopServices, chosen_image, paths::layout};
use image::{DynamicImage, RgbImage, codecs::jpeg::JpegEncoder, imageops::FilterType};
use std::{
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

pub(crate) const LIMITS: chosen_image::Limits = chosen_image::Limits { megabytes: 40, side: 8192 };
/// More than this is not seen behind a veil.
const SIZE: (u32, u32) = (2560, 1440);
const QUALITY: u8 = 90;

/// Reads a chosen file as it will be kept. Slow: not for the thread of the interface.
pub fn prepare(path: &Path) -> Result<DynamicImage, String> {
    let picture = without_bands(chosen_image::read(path, LIMITS)?.into_rgb8());
    let picture = if picture.width() > SIZE.0 || picture.height() > SIZE.1 {
        picture.resize(SIZE.0, SIZE.1, FilterType::Lanczos3)
    } else {
        picture
    };
    Ok(picture)
}

/// Cuts the black bands of the films and of the captures, which would be seen beside the bars of
/// the launcher. A side that is black for longer than a band is part of the picture.
fn without_bands(picture: RgbImage) -> DynamicImage {
    const BLACK: u8 = 12;
    let (width, height) = picture.dimensions();
    let black = |x, y| picture.get_pixel(x, y).0.iter().all(|&part| part <= BLACK);
    let row = |y: u32| (0..width).all(|x| black(x, y));
    let column = |x: u32| (0..height).all(|y| black(x, y));
    let band = |length: u32, is_black: &dyn Fn(u32) -> bool| {
        let limit = length / 4;
        (0..limit).find(|&at| !is_black(at)).unwrap_or(0)
    };
    let top = band(height, &row);
    let bottom = band(height, &|at| row(height - 1 - at));
    let left = band(width, &column);
    let right = band(width, &|at| column(width - 1 - at));
    let picture = DynamicImage::from(picture);
    picture.crop_imm(left, top, width - left - right, height - top - bottom)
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
    use super::{prepare, without_bands};
    use image::{GenericImageView, Rgb, RgbImage, RgbaImage};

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

    #[test]
    fn black_bands_are_cut_and_a_dark_picture_stays_whole() {
        let scene = RgbImage::from_fn(80, 60, |x, y| {
            let inside = (10..56).contains(&y) && x >= 3;
            if inside { Rgb([90, 60, 20]) } else { Rgb([2, 1, 3]) }
        });
        assert_eq!(without_bands(scene).dimensions(), (77, 46));
        let night = RgbImage::from_fn(80, 60, |_, y| Rgb([if y > 40 { 90 } else { 0 }; 3]));
        assert_eq!(without_bands(night).dimensions(), (80, 60));
    }
}
