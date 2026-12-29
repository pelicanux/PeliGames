//! Wood and hard shadows of the Pixel Valley theme.
use super::{category_rail::mix_hsla, palette};
use gpui::{prelude::*, *};
use peligames_desktop::interface::InterfaceTheme;

/// No corner of the interface is rounder than this in the theme.
pub const CORNER: Pixels = px(4.);
/// Secondary text that has a fixed color in the other themes.
pub const NOTE: u32 = 0xc9a679;
const OUTLINE: u32 = 0x3b2418;
const WOOD: u32 = 0xb9824a;
const WOOD_LIGHT: u32 = 0xdcae6c;
const WOOD_DARK: u32 = 0x8a5a33;
const GOLD: u32 = 0xffd766;
/// The outline and the wood inside it.
const FRAME: [f32; 2] = [1., 3.];

pub fn active(cx: &App) -> bool {
    palette(cx).theme == InterfaceTheme::PixelValley
}

fn drop_shadow(height: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: rgba(0x1a0f08b0).into(),
        offset: point(px(0.), px(height)),
        blur_radius: px(0.),
        spread_radius: px(0.),
    }]
}

/// A cover or a banner. Add `frame` as its last child.
pub fn card<E: Styled>(card: E) -> E {
    card.rounded(CORNER).border_color(transparent_black()).shadow(drop_shadow(5.))
}

/// A control raised from the panel.
pub fn button<E: Styled>(button: E) -> E {
    button.border_color(rgb(WOOD_DARK)).shadow(drop_shadow(3.))
}

/// The wood around a card, lit from above. `hover` goes from 0 to 1 and turns it into gold.
pub fn frame(hover: f32) -> impl IntoElement {
    let wood = [WOOD_LIGHT, WOOD, WOOD_DARK]
        .map(|color| mix_hsla(rgb(color).into(), rgb(GOLD).into(), hover));
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let ring = |inset: f32, width: f32, color: Hsla| {
                quad(
                    bounds.inset(px(inset)),
                    px((4. - inset).max(0.)),
                    transparent_black(),
                    px(width),
                    color,
                    BorderStyle::Solid,
                )
            };
            let [outline, width] = FRAME;
            window.paint_quad(ring(outline, width, wood[1]));
            let inner = bounds.inset(px(outline));
            let strip = |top: Pixels| {
                Bounds::new(
                    point(inner.left() + px(2.), top),
                    size(inner.size.width - px(4.), px(1.)),
                )
            };
            window.paint_quad(fill(strip(inner.top()), wood[0]));
            window.paint_quad(fill(strip(inner.bottom() - px(1.)), wood[2]));
            window.paint_quad(ring(0., outline, rgb(OUTLINE).into()));
            window.paint_quad(ring(outline + width, 1., rgb(OUTLINE).into()));
        },
    )
    .absolute()
    // Over the transparent border of the card.
    .top(px(-1.))
    .left(px(-1.))
    .right(px(-1.))
    .bottom(px(-1.))
}
