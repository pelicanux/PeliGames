//! The colors that stand out in a picture, for the launcher to follow.
use crate::{
    DesktopServices, chosen_image,
    color::Hsv,
    kept_picture::{LIMITS, Place},
};
use image::{RgbImage, imageops};

/// One part of the circle of the hues for each of these.
const HUES: usize = 24;
pub const MOST: usize = 5;
/// The points that are looked at, along each side.
const SIDE: u32 = 96;

#[derive(Clone, Copy, Default)]
struct Hue {
    weight: f32,
    rgb: [f32; 3],
}

/// The strongest first. There are none in a picture without colors.
pub fn strongest(picture: &RgbImage) -> Vec<u32> {
    let small = imageops::thumbnail(picture, SIDE, SIDE);
    let mut hues = [Hue::default(); HUES];
    for pixel in small.pixels() {
        let [r, g, b] = pixel.0;
        let color = Hsv::of(u32::from_be_bytes([0, r, g, b]));
        if color.saturation < 0.3 || color.value < 0.2 {
            continue;
        }
        let weight = color.saturation.powi(2) * color.value;
        let hue = &mut hues[(color.hue / 360. * HUES as f32) as usize % HUES];
        hue.weight += weight;
        for (sum, part) in hue.rgb.iter_mut().zip([r, g, b]) {
            *sum += f32::from(part) * weight;
        }
    }
    let mut order: Vec<usize> = (0..HUES).collect();
    order.sort_by(|&a, &b| hues[b].weight.total_cmp(&hues[a].weight));
    // A few points are not a color of the picture.
    let enough = (hues[order[0]].weight * 0.04).max((SIDE * SIDE) as f32 * 0.001);
    let mut chosen: Vec<usize> = Vec::new();
    for hue in order {
        let apart = |&other: &usize| {
            let away = hue.abs_diff(other);
            away.min(HUES - away) > 1
        };
        if hues[hue].weight >= enough && chosen.iter().all(apart) && chosen.len() < MOST {
            chosen.push(hue);
        }
    }
    chosen.into_iter().map(|hue| vivid(hues[hue])).collect()
}

/// The mean of the points of a hue, as alive as an accent has to be.
fn vivid(hue: Hue) -> u32 {
    let [r, g, b] = hue.rgb.map(|sum| (sum / hue.weight).round() as u8);
    let color = Hsv::of(u32::from_be_bytes([0, r, g, b]));
    Hsv { saturation: color.saturation.max(0.6), value: color.value.max(0.75), ..color }.rgb()
}

impl DesktopServices {
    /// The colors of the kept picture. Slow: not for the thread of the interface.
    pub fn picture_colors(&self, place: Place) -> Result<Vec<u32>, String> {
        let path = self.kept_picture(place).ok_or("Escolha uma imagem primeiro.")?;
        Ok(strongest(&chosen_image::read(&path, LIMITS)?.into_rgb8()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn the_color_that_covers_more_comes_first() {
        let picture = RgbImage::from_fn(300, 200, |x, y| match (x, y) {
            (0..180, _) => Rgb([30, 60, 190]),
            (_, 0..150) => Rgb([200, 40, 40]),
            _ => Rgb([120, 120, 120]),
        });
        let colors = strongest(&picture);
        let hues: Vec<f32> = colors.iter().map(|&color| Hsv::of(color).hue.round()).collect();
        assert_eq!(hues, [229., 0.]);
        assert!(colors.iter().all(|&color| Hsv::of(color).value > 0.74));
    }

    #[test]
    fn a_picture_without_colors_has_none() {
        let gray = RgbImage::from_fn(90, 90, |x, _| Rgb([x as u8 * 2; 3]));
        assert!(strongest(&gray).is_empty());
    }
}
