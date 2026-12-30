//! Moulded plastic and colored bands of the Cartridge theme.
use super::category_rail::mix_hsla;
use gpui::{prelude::*, *};
use peligames_scene::retro_stripes::COLORS;

/// No corner of the interface is rounder than this in the theme.
pub const CORNER: Pixels = px(7.);
const EDGE: u32 = 0x17151e;
const LIGHT: u32 = 0xcfccdc;
const PLASTIC: u32 = 0x8f8ba2;
const SHADE: u32 = 0x5c586c;
const LIT: u32 = 0xfff3dc;
/// How wide the plastic around a cover is.
const WIDTH: f32 = 3.;
/// The height of the bands under a cover.
const BANDS: f32 = 4.;

fn shadow(height: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: rgba(0x0c0a12c0).into(),
        offset: point(px(0.), px(height)),
        blur_radius: px(0.),
        spread_radius: px(0.),
    }]
}

/// A cover or a banner. Add `frame` as its last child.
pub fn card<E: Styled>(card: E) -> E {
    card.rounded(CORNER).border_color(transparent_black()).shadow(shadow(5.))
}

/// A control raised from the panel.
pub fn button<E: Styled>(button: E) -> E {
    button.border_color(rgb(SHADE)).shadow(shadow(3.))
}

/// The five colors side by side, filling `bounds`.
fn paint_bands(bounds: Bounds<Pixels>, window: &mut Window) {
    let width = bounds.size.width / COLORS.len() as f32;
    for (index, color) in COLORS.into_iter().enumerate() {
        let origin = bounds.origin + point(width * index as f32, px(0.));
        let band = Bounds::new(origin, size(width, bounds.size.height));
        window.paint_quad(fill(band, rgb(color)));
    }
}

/// The colors along the foot of the bar at the top of the window.
pub fn bands() -> impl IntoElement {
    canvas(|_, _, _| {}, |bounds, _, window, _| paint_bands(bounds, window))
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(px(2.))
}

/// The plastic around a card, lit from above, with the bands at its foot. `hover` goes from 0 to 1
/// and lights it.
pub fn frame(hover: f32) -> impl IntoElement {
    let [light, plastic, shade] =
        [LIGHT, PLASTIC, SHADE].map(|color| mix_hsla(rgb(color).into(), rgb(LIT).into(), hover));
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let ring = |inset: f32, width: f32, color: Hsla| {
                quad(
                    bounds.inset(px(inset)),
                    (CORNER - px(inset)).max(px(0.)),
                    transparent_black(),
                    px(width),
                    color,
                    BorderStyle::Solid,
                )
            };
            let (left, width) = (bounds.left() + CORNER, bounds.size.width - CORNER * 2.);
            let strip =
                |top: Pixels, height: f32| Bounds::new(point(left, top), size(width, px(height)));
            window.paint_quad(ring(1., WIDTH, plastic));
            window.paint_quad(fill(strip(bounds.top() + px(1.), 1.), light));
            window.paint_quad(fill(strip(bounds.bottom() - px(2.), 1.), shade));
            window.paint_quad(ring(0., 1., rgb(EDGE).into()));
            window.paint_quad(ring(1. + WIDTH, 1., rgb(EDGE).into()));
            let foot = bounds.bottom() - px(1. + WIDTH + BANDS);
            window.paint_quad(fill(strip(foot - px(1.), BANDS + 1.), rgb(EDGE)));
            paint_bands(strip(foot, BANDS), window);
        },
    )
    .absolute()
    // Over the transparent border of the card.
    .top(px(-1.))
    .left(px(-1.))
    .right(px(-1.))
    .bottom(px(-1.))
}
