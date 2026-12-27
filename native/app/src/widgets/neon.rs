//! Shapes and finishes of the Neon Wave theme; values from neonWave.css.
use super::{category_rail::mix_hsla, palette, typography};
use gpui::{prelude::*, *};
use peligames_desktop::interface::InterfaceTheme;

const PINK: u32 = 0xff80c8;
const CYAN: u32 = 0x7fe5ed;
const LINE: u32 = 0xbc7ef34d;
const TOP: u32 = 0xff80c880;
const BOTTOM: u32 = 0x7fe5ed59;
/// Large and small corners of the cards.
const CORNERS: [f32; 2] = [12., 5.];

pub fn active(cx: &App) -> bool {
    palette(cx).theme == InterfaceTheme::NeonWave
}

/// Corners of a card, reduced by `inset` for what is inside its border.
pub fn corners(inset: f32) -> Corners<Pixels> {
    let [large, small] = CORNERS.map(|radius| px(radius - inset));
    Corners {
        top_left: large,
        top_right: small,
        bottom_right: large,
        bottom_left: small,
    }
}

pub fn rounded<E: Styled>(element: E, corners: Corners<Pixels>) -> E {
    element
        .rounded_tl(corners.top_left)
        .rounded_tr(corners.top_right)
        .rounded_br(corners.bottom_right)
        .rounded_bl(corners.bottom_left)
}

/// The shape of a library card. `hover` goes from 0 to 1. Add `frame` as its last child.
pub fn card<E: Styled>(card: E, hover: f32, cx: &App) -> E {
    let card = rounded(card, corners(0.)).border_color(transparent_black());
    if palette(cx).performance {
        return card.shadow(Vec::new());
    }
    let shadow = |color: u32, opacity: f32, y: f32, blur: f32, spread: f32| BoxShadow {
        color: Hsla::from(rgba(color)).opacity(opacity),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
    };
    let rest = 1. - hover;
    let mut shadows = Vec::with_capacity(5);
    if rest > 0. {
        shadows.push(shadow(0x03031052, rest, 8., 20., 0.));
        shadows.push(shadow(0x7fe5ed1a, rest, 1., 0., 0.));
    }
    if hover > 0. {
        shadows.push(shadow(0x02030e6b, hover, 7., 20., 0.));
        shadows.push(shadow(0xbe4cdb36, hover, 0., 18., 0.));
        shadows.push(shadow(0xff80c824, hover, 0., 0., 1.));
    }
    card.shadow(shadows)
}

/// The border of a card: pink above, cyan below and violet at the sides. A GPUI border has one
/// color, so the same outline is painted once for each part.
pub fn frame(hover: f32) -> impl IntoElement {
    let mix = |rest: u32, hot: u32| mix_hsla(rgba(rest).into(), rgb(hot).into(), hover);
    let (top, side, bottom) = (mix(TOP, PINK), mix(LINE, PINK), mix(BOTTOM, CYAN));
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            // Where the colors meet: the middle of the small corners.
            let edge = px(CORNERS[1] * 0.5);
            let outline = |color| {
                quad(
                    bounds,
                    corners(0.),
                    transparent_black(),
                    px(1.),
                    color,
                    BorderStyle::Solid,
                )
            };
            let part = |start: Pixels, end: Pixels| ContentMask {
                bounds: Bounds::from_corners(
                    point(bounds.left(), start),
                    point(bounds.right(), end),
                ),
            };
            for (mask, color) in [
                (part(bounds.top(), bounds.top() + edge), top),
                (part(bounds.top() + edge, bounds.bottom() - edge), side),
                (part(bounds.bottom() - edge, bounds.bottom()), bottom),
            ] {
                window.with_content_mask(Some(mask), |window| window.paint_quad(outline(color)));
            }
        },
    )
    .absolute()
    // Over the transparent border of the card.
    .top(px(-1.))
    .left(px(-1.))
    .right(px(-1.))
    .bottom(px(-1.))
}

/// The key that starts a game.
pub fn play_key(size: f32, opacity: f32) -> Div {
    let gradient = |start: u32, end: u32| {
        linear_gradient(
            145.,
            linear_color_stop(rgb(start), 0.),
            linear_color_stop(rgb(end), 1.),
        )
    };
    div()
        .relative()
        .size(px(size))
        .rounded(px(9.))
        .bg(gradient(0xa6f4f1, 0x56c8e6))
        .hover(|key| key.bg(gradient(0xe1ffff, 0x84e9f0)))
        .opacity(opacity)
        .shadow(vec![
            BoxShadow {
                color: rgb(0x17435b).into(),
                offset: point(px(0.), px(3.)),
                blur_radius: px(0.),
                spread_radius: px(0.),
            },
            BoxShadow {
                color: rgba(0x4acae33d).into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(12.),
                spread_radius: px(0.),
            },
        ])
        .child(highlight(9., 0.65))
}
pub const PLAY_INK: u32 = 0x111329;

/// `inset 0 1px 0 rgba(255, 255, 255, opacity)` on the straight part of the upper edge.
fn highlight(radius: f32, opacity: f32) -> Div {
    div()
        .absolute()
        .top_0()
        .left(px(radius * 0.5))
        .right(px(radius * 0.5))
        .h(px(1.))
        .bg(white().opacity(opacity))
}

/// Library toolbar controls.
pub fn toolbar<E: Styled>(control: E) -> E {
    control
        .rounded(px(10.))
        .border_color(rgba(0xaa84d14d))
        .bg(rgba(0x110f24a8))
}

/// The button that adds a game.
pub fn primary(button: Stateful<Div>) -> Stateful<Div> {
    button
        .rounded(px(10.))
        .border_color(rgba(0xf1a3f573))
        .bg(linear_gradient(
            150.,
            linear_color_stop(rgb(0x6d3f8d), 0.),
            linear_color_stop(rgb(0x452958), 1.),
        ))
        .text_color(rgb(0xffe9fb))
        .shadow(vec![BoxShadow {
            color: rgba(0x0e0a1ecc).into(),
            offset: point(px(0.), px(2.)),
            blur_radius: px(0.),
            spread_radius: px(0.),
        }])
        .child(highlight(10., 0.14))
}

/// Store and platform labels over the covers.
pub fn badge<E: Styled>(badge: E) -> E {
    badge
        .rounded(px(5.))
        .border_1()
        .border_color(rgba(0x9c83c74d))
        .bg(rgba(0x0c0a1de0))
}

/// The favorite button over the covers.
pub fn favorite<E: Styled>(button: E) -> E {
    button
        .rounded(px(8.))
        .border_1()
        .border_color(rgba(0xff80c866))
        .bg(rgba(0x190d23e0))
}
pub const FAVORITE_INK: u32 = 0xffacda;
pub const CAPTION: u32 = 0xeae0f5;
pub const CAPTION_NOTE: u32 = 0xa8a3bd;

/// Text and underline of the selected game tab.
pub fn selected_tab(text: u32, underline: Hsla, cx: &App) -> (u32, Hsla) {
    if active(cx) {
        (0xffd2ef, rgb(PINK).into())
    } else {
        (text, underline)
    }
}

/// Title of a library section, with its spacing and soft pink glow.
pub fn section_title(title: &str, size: f32, line_height: f32, cx: &App) -> impl IntoElement {
    let glow = !palette(cx).performance;
    let spacing = size * 0.025;
    div()
        .flex()
        .font_family(typography::WAVE)
        .font_weight(FontWeight(650.))
        .text_size(px(size))
        .line_height(px(line_height))
        .text_color(rgb(0xf9ddf6))
        .children(typography::characters(title).map(move |character| {
            div()
                .relative()
                .mr(px(spacing))
                .when(glow, |letter| letter.child(letter_glow(character.clone(), size, line_height)))
                .child(character)
        }))
}

/// `text-shadow: 0 0 16px`, as faint copies around the letter.
fn letter_glow(character: SharedString, size: f32, line_height: f32) -> impl IntoElement {
    const RINGS: [(f32, usize); 2] = [(3., 6), (7., 10)];
    canvas(
        move |_, window, _| {
            let mut style = window.text_style();
            style.color = Hsla::from(rgb(0xee68cb)).opacity(0.2 / 16.);
            let run = style.to_run(character.len());
            window.text_system().shape_line(character, px(size), &[run], None)
        },
        move |bounds, line, window, cx| {
            for (radius, steps) in RINGS {
                for step in 0..steps {
                    let angle = step as f32 / steps as f32 * std::f32::consts::TAU;
                    let offset = point(px(angle.cos() * radius), px(angle.sin() * radius));
                    let _ = line.paint(bounds.origin + offset, px(line_height), window, cx);
                }
            }
        },
    )
    .absolute()
    .inset_0()
}
