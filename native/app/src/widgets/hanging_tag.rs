//! A tag that hangs from the edge over it: wide at the top, narrower at its round foot.
use super::palette;
use gpui::{prelude::*, *};

/// How much narrower each side is at the foot.
pub const SLOPE: f32 = 13.;
const CORNER: f32 = 9.;

/// The outline from the top left to the top right, `inset` from the bounds.
fn outline(mut path: PathBuilder, bounds: Bounds<Pixels>, inset: f32) -> PathBuilder {
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height) - inset);
    let at = |x: f32, y: f32| bounds.origin + point(px(x), px(y));
    let length = SLOPE.hypot(height);
    // Where the side ends for the corner to begin.
    let (aside, up) = (SLOPE * CORNER / length, height * CORNER / length);
    let foot = SLOPE + inset;
    path.move_to(at(inset, 0.));
    path.line_to(at(foot - aside, height - up));
    path.curve_to(at(foot + CORNER, height), at(foot, height));
    path.line_to(at(width - foot - CORNER, height));
    path.curve_to(at(width - foot + aside, height - up), at(width - foot, height));
    path.line_to(at(width - inset, 0.));
    path
}

/// The tag itself, to be the first child of what it holds, which has to be `relative`.
pub fn hanging_tag(cx: &App) -> impl IntoElement {
    let colors = palette(cx);
    let body = Hsla::from(colors.card);
    let shade = black().opacity(if colors.light { 0.12 } else { 0.32 });
    let accent = Hsla::from(rgb(colors.accent));
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let mut paint = |path: PathBuilder, color: Background| {
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            };
            let below = Bounds { origin: bounds.origin + point(px(0.), px(2.)), ..bounds };
            paint(outline(PathBuilder::fill(), below, 0.), shade.into());
            paint(outline(PathBuilder::fill(), bounds, 0.), body.into());
            // The edge gets the color of the person towards the foot.
            let edge = linear_gradient(
                180.,
                linear_color_stop(accent.opacity(0.12), 0.),
                linear_color_stop(accent.opacity(0.75), 1.),
            );
            paint(outline(PathBuilder::stroke(px(1.2)), bounds, 0.6), edge);
        },
    )
    .absolute()
    .inset_0()
}
