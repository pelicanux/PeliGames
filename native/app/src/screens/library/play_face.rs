//! How a play button looks and moves, the same wherever there is one: the green that turns yellow
//! while the game is prepared and red while it is open, the light that crosses it, its glow and
//! the ship that flies on its edge.
use super::{
    play_arcade::Arcade,
    play_state::{PLAY_FILLS, PlayState},
};
use crate::screens::details::motion::mix;
use gpui::{prelude::*, *};
use peligames_desktop::nav_hover::NavHover;
use std::{cell::RefCell, time::Instant};

const HOVER_SWEEP_SECONDS: f32 = 0.52;
const FILL_TRANSITION_SECONDS: f64 = 0.42;
const PLAY_EDGE: u32 = 0x29d5ad;
const LOADING_EDGE: u32 = 0xffdf6b;
const STOP_EDGE: u32 = 0xff5c5c;

/// What a play button remembers from one frame to the next.
#[derive(Default)]
pub(crate) struct PlayMotion {
    pointed_since: Option<Instant>,
    arcade: Arcade,
    blend: RefCell<NavHover>,
}

pub(crate) struct PlayFace {
    /// The body, which fills the button and grows out of it.
    pub frame: Div,
    /// What crosses it, over the body.
    pub light: Vec<AnyElement>,
    pub ink: Hsla,
}

impl PlayMotion {
    /// The mouse, or the focus, arrived at the button or left it.
    pub fn point(&mut self, on: bool) {
        self.pointed_since = on.then(|| self.pointed_since.unwrap_or_else(Instant::now));
    }

    pub fn moving(&self, clock: f64) -> bool {
        self.blend.borrow().moving(clock)
    }

    /// The button of the game `id`. `clock` is the one of the animations of the window.
    pub fn face(
        &self,
        id: &str,
        state: &PlayState,
        radius: f32,
        clock: f64,
        reduced: bool,
    ) -> PlayFace {
        let blend = |name: &str, on: bool, seconds: f64| {
            let key = format!("{name}-{id}");
            self.blend.borrow_mut().sample_color(&key, on, clock, reduced, seconds)
        };
        let pointed = self.pointed_since.filter(|_| state.actionable() && !state.active);
        let sweep = pointed
            .filter(|since| !reduced && since.elapsed().as_secs_f32() < HOVER_SWEEP_SECONDS)
            .map(play_hover_sweep);
        let hover_amount = blend("pointed", pointed.is_some(), 0.18);
        let zoom = if reduced { 0. } else { hover_amount };
        let (preparing, stop_state) = (state.preparing(), state.running || state.stopping);
        let loading_amount = blend("loading", preparing, FILL_TRANSITION_SECONDS);
        let stop_amount = blend("running", stop_state, FILL_TRANSITION_SECONDS);
        // Keep the red sweep independent from loading so stopping returns straight to green.
        let loading_amount =
            if !stop_state && stop_amount > 0. && !preparing { 0. } else { loading_amount };
        let loading_weight = (loading_amount / (1. - stop_amount).max(f32::EPSILON)).min(1.);
        let [play_fill_colors, loading_fill_colors, stop_fill_colors] =
            PLAY_FILLS.map(|(top, bottom)| [rgb(top), rgb(bottom)]);
        let (left_fill, right_fill, left_fraction) = if stop_amount > 0. {
            let base = mix_fill(play_fill_colors, loading_fill_colors, loading_weight);
            (base, stop_fill_colors, 1. - stop_amount)
        } else {
            (loading_fill_colors, play_fill_colors, loading_amount)
        };
        let blend_state =
            |play, loading, stop| mix(mix(play, loading, loading_weight), stop, stop_amount);
        let edge = Hsla::from(blend_state(rgb(PLAY_EDGE), rgb(LOADING_EDGE), rgb(STOP_EDGE)));
        let arcade = self.arcade.layer(preparing, state.running && !state.stopping, reduced, edge);
        let shadow = blend_state(rgba(0x0d997b35), rgba(0xffdf6b57), rgba(0xff5c5c59));
        let frame = div()
            .absolute()
            .left(px(-3.5 * zoom))
            .right(px(-3.5 * zoom))
            .top(px(-1. * zoom))
            .bottom(px(-1. * zoom))
            .rounded(px(radius))
            .border_1()
            .border_color(edge.blend(white().opacity(0.2 * hover_amount)))
            .child(play_fill(left_fill, right_fill, left_fraction, radius - 1.))
            .shadow(vec![
                BoxShadow {
                    color: shadow.into(),
                    offset: point(px(0.), px(8.)),
                    blur_radius: px(24.),
                    spread_radius: px(0.),
                },
                BoxShadow {
                    color: edge.opacity(0.46 * hover_amount),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(15.),
                    spread_radius: px(1.),
                },
            ]);
        let dark = loading_amount >= 0.45;
        PlayFace {
            frame,
            light: sweep.into_iter().chain(arcade).collect(),
            ink: if dark { rgb(0x251900).into() } else { white() },
        }
    }
}

fn mix_fill(left: [Rgba; 2], right: [Rgba; 2], amount: f32) -> [Rgba; 2] {
    [mix(left[0], right[0], amount), mix(left[1], right[1], amount)]
}

fn play_fill(
    left_color: [Rgba; 2],
    right_color: [Rgba; 2],
    left_fraction: f32,
    radius: f32,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let radius = window.limit_corner(px(radius));
            let draw = |window: &mut Window, amount| {
                let [top, bottom] = mix_fill(left_color, right_color, amount);
                window.paint_quad(
                    fill(
                        bounds,
                        linear_gradient(
                            120.,
                            linear_color_stop(top, 0.),
                            linear_color_stop(bottom, 1.),
                        ),
                    )
                    .corner_radii(radius),
                );
            };
            if left_fraction == 0. || left_fraction == 1. {
                draw(window, 1. - left_fraction);
                return;
            }

            let feather = px(12.);
            let front =
                bounds.left() - feather + (bounds.size.width + feather * 2.) * left_fraction;
            let band = |start: Pixels, end: Pixels| {
                Bounds::from_corners(
                    point(start.max(bounds.left()).min(bounds.right()), bounds.top()),
                    point(end.max(bounds.left()).min(bounds.right()), bounds.bottom()),
                )
            };
            let mut draw_band = |bounds: Bounds<Pixels>, t| {
                if bounds.size.width > px(0.) {
                    window.with_content_mask(Some(ContentMask { bounds }), |window| {
                        draw(window, t);
                    });
                }
            };
            draw_band(band(bounds.left(), front - feather), 0.);
            let steps = 6;
            let step_width = feather * 2. / steps as f32;
            for step in 0..steps {
                let left = front - feather + step_width * step as f32;
                let amount = (step as f32 + 0.5) / steps as f32;
                let eased = amount * amount * (3. - 2. * amount);
                draw_band(band(left, left + step_width), eased);
            }
            draw_band(band(front + feather, bounds.right()), 1.);
        },
    )
    .absolute()
    .inset_0()
}

fn play_hover_sweep(started: Instant) -> AnyElement {
    let light = white().blend(Hsla::from(rgb(PLAY_EDGE)).opacity(0.28));
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let progress = (started.elapsed().as_secs_f32() / HOVER_SWEEP_SECONDS).min(1.);
            if progress < 1. {
                paint_play_sweep(window, bounds, light, progress, -0.18, 0.34);
                window.request_animation_frame();
            }
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

fn paint_play_sweep(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    color: Hsla,
    progress: f32,
    start: f32,
    strength: f32,
) {
    let position = start + (1.18 - start) * progress;
    let center = bounds.left() + bounds.size.width * position;
    let top = bounds.top() + px(3.);
    let bottom = bounds.bottom() - px(3.);
    let slope = px(20.);
    let half_width = px(27.);
    let clear = color.opacity(0.);
    let light = color.opacity(strength * (progress * std::f32::consts::PI).sin());
    let clip = Bounds::from_corners(
        point(bounds.left() + px(9.), top),
        point(bounds.right() - px(9.), bottom),
    );

    window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
        for (left, right, from, to) in [
            (center - half_width, center, clear, light),
            (center, center + half_width, light, clear),
        ] {
            let mut strip = PathBuilder::fill();
            strip.move_to(point(left + slope, top));
            strip.line_to(point(right + slope, top));
            strip.line_to(point(right - slope, bottom));
            strip.line_to(point(left - slope, bottom));
            strip.close();
            if let Ok(strip) = strip.build() {
                window.paint_path(
                    strip,
                    linear_gradient(
                        128.,
                        linear_color_stop(from, 0.19),
                        linear_color_stop(to, 0.81),
                    ),
                );
            }
        }
    });
}
