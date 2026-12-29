//! A cover that turns like a card. GPUI only draws upright pictures, so it is painted in narrow
//! columns, each with the height that the perspective gives it.
use gpui::*;
use std::sync::Arc;

/// Distance of the eye, in widths of the cover.
const EYE: f32 = 3.2;
/// Width of a column, in pixels of the screen.
const COLUMN: f32 = 2.;
/// Over the picture of the back, for what is written on it to be read.
pub(crate) const VEIL: u32 = 0x080a109e;

#[derive(Clone, Default)]
pub(crate) struct Faces {
    pub front: Option<Arc<RenderImage>>,
    pub back: Option<Arc<RenderImage>>,
}

/// The place on the cover seen at `x` from its middle and how much nearer it is, for a cover of
/// width 1 turned by `angle`.
fn seen_at(x: f32, angle: f32) -> (f32, f32) {
    let (sin, cos) = angle.sin_cos();
    let along = x * EYE / (cos * EYE + x * sin);
    (along, EYE / (EYE - along * sin))
}

/// Where the edge at `side`, -1 or 1, is seen.
fn edge_at(side: f32, angle: f32) -> f32 {
    let (sin, cos) = angle.sin_cos();
    let along = side * 0.5;
    along * cos * EYE / (EYE - along * sin)
}

/// Paints the cover turned by `turn`: 0 is the front, 1 is the back and both are upright.
pub(crate) fn paint_turned(
    window: &mut Window,
    area: Bounds<Pixels>,
    radius: f32,
    turn: f32,
    faces: &Faces,
) {
    let behind = turn > 0.5;
    let picture = if behind { &faces.back } else { &faces.front };
    let veil = |light: f32| {
        let ink = rgba(if behind { VEIL } else { 0x00000000 });
        // Darker the more it is turned away from the eye.
        Rgba { a: 1. - (1. - ink.a) * (1. - 0.45 * (1. - light)), ..ink }
    };
    if turn <= 0. || turn >= 1. {
        let corners = Corners::all(window.limit_corner(px(radius)));
        match picture {
            Some(picture) => {
                let _ = window.paint_image(area, corners, picture.clone(), 0, false);
            }
            None => window.paint_quad(fill(area, rgb(BLANK)).corner_radii(corners)),
        }
        if behind {
            window.paint_quad(fill(area, veil(1.)).corner_radii(corners));
        }
        return;
    }
    let angle = (turn - if behind { 1. } else { 0. }) * std::f32::consts::PI;
    let shade = veil(angle.cos());
    let (width, height) = (f32::from(area.size.width), f32::from(area.size.height));
    let (middle, center) = (f32::from(area.center().x), f32::from(area.center().y));
    let radius = (radius / width).min(0.5);
    let device = window.scale_factor();
    // On whole pixels of the screen, for two columns to meet without a line between them.
    let [first, last] = [-1., 1.]
        .map(|side| ((middle + edge_at(side, angle) * width) * device).round());
    let mut left = first;
    while left < last {
        let right = (left + COLUMN).min(last);
        let x = ((left + right) / 2. / device - middle) / width;
        let (along, near) = seen_at(x, angle);
        // The round corners, cut from the top and the bottom of the column.
        let beyond = (along.abs() - (0.5 - radius)).clamp(0., radius);
        let cut = (radius - (radius * radius - beyond * beyond).sqrt()) * width * near;
        let tall = height * near;
        let column = Bounds::from_corners(
            point(px(left / device), px(center - tall / 2. + cut)),
            point(px(right / device), px(center + tall / 2. - cut)),
        );
        left = right;
        let Some(picture) = picture else {
            window.paint_quad(fill(column, rgb(BLANK)));
            window.paint_quad(fill(column, shade));
            continue;
        };
        // How much narrower the picture is here than facing the eye.
        let wide = width * angle.cos() * near * near;
        let plane = Bounds::new(
            point(px(middle + x * width - (along + 0.5) * wide), px(center - tall / 2.)),
            size(px(wide), px(tall)),
        );
        let picture = picture.clone();
        let _ = window.paint_image_unsnapped(plane, column, Corners::default(), picture, 0, false);
        window.paint_quad(fill(column, shade));
    }
}

/// A side without a picture, or whose picture is still being loaded.
const BLANK: u32 = 0x1b2036;

#[cfg(test)]
mod tests {
    use super::{edge_at, seen_at};

    #[test]
    fn it_narrows_to_its_edge_and_the_side_that_comes_forward_is_bigger() {
        for angle in [0_f32, 0.4, 0.9, 1.4, -0.7] {
            let (left, right) = (edge_at(-1., angle), edge_at(1., angle));
            assert!(right - left <= angle.cos() * 1.06 + 0.001, "{angle}: {left} to {right}");
            for (side, x) in [(-0.5, left), (0.5, right)] {
                let (along, near) = seen_at(x, angle);
                assert!((along - side).abs() < 0.001, "{angle}: {along}");
                assert_eq!(near > 1.001, side * angle > 0.001, "{angle}: {near}");
            }
        }
    }
}
