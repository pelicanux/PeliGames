//! The look of a member of the project: the letters of the name, what is around the picture, what
//! is behind the card and the cartridge.
mod backdrop;
pub mod cartridge;
mod moving;
mod name;

pub use backdrop::{backdrop, backdrop_beside};
pub use name::name;

use gpui::{prelude::*, *};
use peligames_desktop::matrix::chat::{Backdrop, Frame};

fn of(color: u32) -> Hsla {
    rgb(color).into()
}

/// The backdrop of a card, or none for who is not a member.
pub fn backdrop_of(card: Option<peligames_desktop::matrix::chat::MemberCard>) -> Backdrop {
    card.map_or(Backdrop::None, |card| card.style.backdrop)
}

/// The colors of the texts over a backdrop, which is dark in every theme.
pub fn ink(backdrop: Backdrop) -> Option<[Hsla; 2]> {
    (backdrop != Backdrop::None).then(|| [white(), white().opacity(0.82)])
}

/// What is written over a backdrop, on something dark enough to always be read, after the `badge`
/// of the person.
pub fn label(backdrop: Backdrop, badge: Option<impl IntoElement>, lines: Div, scale: f32) -> Div {
    let holder = div()
        .min_w_0()
        .max_w_full()
        .flex()
        .items_center()
        .gap(px(8. * scale))
        .children(badge)
        .child(lines.min_w_0());
    if backdrop == Backdrop::None {
        return holder;
    }
    holder.px(px(9. * scale)).py(px(4. * scale)).rounded(px(9. * scale)).bg(rgba(0x0a0c16e0))
}

/// A short text with a dark line around the letters, to be read over any part of a backdrop.
pub fn outlined(backdrop: Backdrop, text: String) -> Div {
    let line = div().relative().whitespace_nowrap();
    if backdrop == Backdrop::None {
        return line.child(text);
    }
    let around = [(-1., 0.), (1., 0.), (0., -1.), (0., 1.), (-1., -1.), (1., -1.), (-1., 1.), (1., 1.)];
    line.children(around.map(|(x, y)| {
        let copy = div().absolute().left(px(x)).top(px(y));
        copy.text_color(rgba(0x05070fd9)).child(text.clone())
    }))
    .child(div().relative().child(text))
}

/// What is behind a button over a backdrop, for its drawing not to be mixed with it.
pub fn solid(backdrop: Backdrop, radius: Pixels, cx: &App) -> Div {
    let colors = super::palette(cx);
    div().when(backdrop != Backdrop::None, |d| d.rounded(radius).bg(rgb(colors.surface)))
}

/// How round the picture inside the frame is.
pub fn picture_radius(frame: Frame, side: f32) -> f32 {
    if frame == Frame::Pixel { side * 0.08 } else { side / 2. }
}

/// The picture of someone with the frame around it, which takes no room. It is all in whole pixels,
/// for the frame to be as wide on every side.
pub fn framed(picture: Div, frame: Frame, side: f32) -> Div {
    let holder = div().relative().flex_shrink_0().size(px(side));
    if let Some(motion) = moving::of_frame(frame) {
        return holder.child(picture).child(moving::frame(motion, side));
    }
    let width = (side * 0.07).round().max(2.);
    let around = |room: f32| {
        div().absolute().inset(px(-room.round())).rounded_full().keep_corners()
    };
    let glow = |color: u32| {
        vec![BoxShadow {
            color: of(color).opacity(0.75),
            offset: point(px(0.), px(0.)),
            blur_radius: px(width * 3.5),
            spread_radius: px(width * 0.4),
        }]
    };
    match frame {
        Frame::None => holder.child(picture),
        Frame::Ring => holder
            .child(around(width * 1.7).border(px(width)).border_color(of(0x2f9bff)))
            .child(picture),
        Frame::Coin => holder
            .child(
                around(width * 1.5)
                    .border(px((width * 0.5).round()))
                    .border_color(of(0x7a5207))
                    .bg(linear_gradient(
                        150.,
                        linear_color_stop(of(0xffe9a0), 0.),
                        linear_color_stop(of(0xc07f12), 1.),
                    )),
            )
            .child(picture),
        Frame::Neon => holder
            .child(
                around(width).border(px(width)).border_color(of(0xff9be6)).shadow(glow(0xff3fc7)),
            )
            .child(picture),
        Frame::Pixel => holder.child(pixels(width)).child(picture),
        // They were drawn above.
        Frame::Orbit | Frame::BlackHole | Frame::Psychedelic | Frame::Aura => holder.child(picture),
    }
}

/// A square of blocks without its corners, lit from above.
fn pixels(block: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let [light, dark] = [0xa5ec7d, 0x5da33a].map(of);
            let (outer, side) = (bounds.dilate(px(block)), px(block));
            let long = bounds.size.width;
            let (left, top) = (bounds.left(), bounds.top());
            let strips = [
                (point(left, outer.top()), size(long, side), light),
                (point(outer.left(), top), size(side, long), light),
                (point(left, bounds.bottom()), size(long, side), dark),
                (point(bounds.right(), top), size(side, long), dark),
            ];
            for (origin, size, color) in strips {
                window.paint_quad(fill(Bounds::new(origin, size), color));
            }
        },
    )
    .absolute()
    .inset_0()
}
