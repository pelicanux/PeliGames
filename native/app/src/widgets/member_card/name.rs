//! The letters of a name.
use super::of;
use crate::widgets::typography;
use gpui::{prelude::*, *};
use peligames_desktop::matrix::chat::NameStyle;
use std::{
    sync::OnceLock,
    time::{Duration, Instant},
};
use unicode_segmentation::UnicodeSegmentation;

/// The rainbow moves in steps: a whole frame of the screen for each would cost too much.
const STEP: Duration = Duration::from_millis(100);
const TURN: Duration = Duration::from_secs(4);

/// Where the rainbow is in its turn, the same for all the names.
fn turn() -> f32 {
    static START: OnceLock<Instant> = OnceLock::new();
    let elapsed = START.get_or_init(Instant::now).elapsed();
    (elapsed.as_secs_f32() / TURN.as_secs_f32()).fract()
}

/// `name` in one line, cut when it does not fit. `still` stops the rainbow.
pub fn name(name: String, style: NameStyle, text_size: Pixels, still: bool) -> Div {
    let line = div().relative().min_w_0().truncate().text_size(text_size);
    let colored = |color: &dyn Fn(f32) -> Hsla| {
        let letters: Vec<_> = name.grapheme_indices(true).collect();
        let last = letters.len().saturating_sub(1).max(1) as f32;
        let ranges: Vec<_> = letters
            .iter()
            .enumerate()
            .map(|(index, (at, letter))| {
                (*at..at + letter.len(), HighlightStyle::color(color(index as f32 / last)))
            })
            .collect();
        StyledText::new(name.clone()).with_highlights(ranges)
    };
    match style {
        NameStyle::Plain => line.child(name),
        NameStyle::Fade => line.child(colored(&|at| along(&[0x5fd0ff, 0xb18cff, 0xff8cc6], at))),
        NameStyle::Gold => {
            line.child(colored(&|at| along(&[0xe0a11f, 0xffe9a0, 0xf0b429, 0xffe08a], at)))
        }
        NameStyle::Neon => line
            .children(halo().map(|(x, y)| {
                let glow = of(0xff3fc7).opacity(0.13);
                div()
                    .absolute()
                    .inset_0()
                    .left(px(x))
                    .top(px(y))
                    .truncate()
                    .text_color(glow)
                    .child(name.clone())
            }))
            .child(div().relative().truncate().text_color(of(0xffb3ec)).child(name.clone())),
        NameStyle::Pixel => line
            .font_family(typography::RETRO)
            .text_size(text_size * 1.35)
            .text_color(of(0xa5ec7d))
            .child(name),
        NameStyle::Rainbow => {
            let past = if still { 0. } else { turn() };
            line.child(colored(&|at| hsla((at * 0.8 + 1. - past).fract(), 1., 0.72, 1.)))
                .when(!still, |d| d.child(tick()))
        }
    }
}

/// The color at `at`, from 0 to 1, of a line that passes by all of `colors`.
fn along(colors: &[u32], at: f32) -> Hsla {
    let place = at.clamp(0., 1.) * (colors.len() - 1) as f32;
    let index = (place as usize).min(colors.len() - 2);
    let [from, to] = [colors[index], colors[index + 1]].map(rgb);
    let part = place - index as f32;
    let mix = |from: f32, to: f32| from + (to - from) * part;
    Rgba { r: mix(from.r, to.r), g: mix(from.g, to.g), b: mix(from.b, to.b), a: 1. }.into()
}

fn halo() -> [(f32, f32); 12] {
    std::array::from_fn(|index| {
        let angle = index as f32 * std::f32::consts::TAU / 12.;
        let radius = if index % 2 == 0 { 1.2 } else { 2.4 };
        (angle.cos() * radius, angle.sin() * radius)
    })
}

/// Asks for the next step while the name is in sight, in a window that is in use.
fn tick() -> impl IntoElement {
    canvas(
        |bounds, window, cx| window.request_frame_after(STEP, bounds, cx),
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

#[cfg(test)]
mod tests {
    use super::{along, of};
    use gpui::Rgba;

    #[test]
    fn the_colors_go_from_the_first_to_the_last() {
        let colors = [0xff0000, 0x00ff00, 0x0000ff];
        for (at, color) in [(0., 0xff0000), (0.5, 0x00ff00), (1., 0x0000ff), (7., 0x0000ff)] {
            assert_eq!(Rgba::from(along(&colors, at)), Rgba::from(of(color)), "{at}");
        }
    }
}
