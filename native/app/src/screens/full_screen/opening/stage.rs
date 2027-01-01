//! What the drawings of the openings share: the screen, the time and the brand in the end.
use crate::{
    screens::library::console::Pen,
    widgets::{brand, typography::RETRO},
};
use gpui::{prelude::*, *};

/// The stripes of the cartridges.
pub const STRIPES: [u32; 5] = [0xe2504f, 0xf2902c, 0xf6c84a, 0x2cb8a0, 0x3f7fe0];
pub const LOGO: f32 = 230.;
const NAME: f32 = 92.;

/// How much of the time between two moments has passed, from 0 to 1.
pub fn part(time: f32, from: f32, to: f32) -> f32 {
    ((time - from) / (to - from)).clamp(0., 1.)
}

/// Arrives slowly.
pub fn arrive(part: f32) -> f32 {
    1. - (1. - part).powi(3)
}

/// Goes a little too far and comes back.
pub fn pop(part: f32) -> f32 {
    let rest = 1. - part;
    1. + rest * rest * (1.7 - 2.7 * rest)
}

/// A place for `index` that looks like chance and is always the same.
pub fn scatter(index: usize, step: f32) -> f32 {
    (index as f32 * step + 0.21).fract()
}

pub fn ink(color: u32) -> Hsla {
    rgb(color).into()
}

/// The screen, in the units of the window, and the seconds since the opening began.
#[derive(Clone, Copy)]
pub struct Stage {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub time: f32,
    /// When what matters happens, which is also heard.
    pub moment: f32,
}

impl Stage {
    pub fn of(&self, base: f32) -> f32 {
        base * self.scale
    }

    /// How much passed between two times counted from the moment.
    pub fn after(&self, from: f32, to: f32) -> f32 {
        part(self.time, self.moment + from, self.moment + to)
    }

    /// Paints over the whole screen with points of `side`.
    pub fn paint(self, side: f32, draw: impl FnOnce(&mut Pen, &Self) + 'static) -> AnyElement {
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                draw(&mut Pen { origin: bounds.origin, side: px(side), window }, &self);
            },
        )
        .absolute()
        .inset_0()
        .into_any_element()
    }

    /// The logo and the name, with the middle at `middle` of the height.
    pub fn brand(&self, middle: f32, shown: f32, size: f32) -> Div {
        let logo = self.of(LOGO);
        self.signed(middle, (shown, shown), brand::logo(logo).size(px(logo * size)), 0.)
    }

    /// The same with any picture of the logo, and how much of it and of the name is seen. The colors of the name are `split` by some points.
    pub fn signed(&self, middle: f32, (shown, named): (f32, f32), logo: Img, split: f32) -> Div {
        let (side, letters) = (self.of(LOGO), self.of(NAME));
        let top = self.height * middle - (side + letters) / 2.;
        let name = |moved: f32, peli: Hsla, games: Hsla| {
            div()
                .absolute()
                .left(px(self.of(moved)))
                .w_full()
                .flex()
                .justify_center()
                .child(div().text_color(peli).child("Peli"))
                .child(div().text_color(games).child("Games"))
        };
        let split = (split > 0.1).then(|| {
            let (red, blue) = (ink(0xff3b5c).opacity(0.7), ink(0x33e1ff).opacity(0.7));
            [name(-split, red, red), name(split, blue, blue)]
        });
        div()
            .absolute()
            .top(px(top))
            .left_0()
            .w_full()
            .h(px(side + letters))
            .child(
                div()
                    .opacity(shown)
                    .w_full()
                    .h(px(side))
                    .flex()
                    .items_center()
                    .justify_center()
                    // The play looks in the middle with a little less on its left.
                    .child(logo.relative().left(px(side * 0.05))),
            )
            .child(
                div()
                    .relative()
                    .opacity(named)
                    .w_full()
                    .h(px(letters))
                    .font_family(RETRO)
                    .text_size(px(letters))
                    .line_height(px(letters))
                    .children(split.into_iter().flatten())
                    .child(name(0., white(), ink(0x3f9bff))),
            )
    }
}

/// Words in the letters of the old games.
pub fn words(text: String, letters: f32, color: Hsla) -> Div {
    div()
        .absolute()
        .font_family(RETRO)
        .text_size(px(letters))
        .line_height(px(letters))
        .text_color(color)
        .whitespace_nowrap()
        .child(text)
}
