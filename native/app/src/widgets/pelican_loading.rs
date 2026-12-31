//! What is seen while something comes: the pelican in the middle of an arc that turns around it.
use super::{brand, palette};
use gpui::{prelude::*, *};
use std::{
    f32::consts::{FRAC_PI_2, PI, TAU},
    time::Duration,
};

/// The part of the side that the pelican takes.
const PELICAN: f32 = 0.66;
/// How far to the right it goes, as a part of its size, for the three tips of the play to be
/// at the same distance from the arc.
const TO_THE_RIGHT: f32 = 0.09;
/// The width of the arc, for a side of 1.
const ARC: f32 = 0.027;

pub fn pelican_loading(cx: &App, side: Pixels, still: bool) -> AnyElement {
    let accent = Hsla::from(rgb(palette(cx).accent));
    let whole = f32::from(side) * PELICAN;
    let pelican = brand::logo(whole).relative().left(px(whole * TO_THE_RIGHT));
    let (orbit, pelican) = if still {
        (orbit(accent, 0.).into_any_element(), pelican.into_any_element())
    } else {
        let turning = div().absolute().inset_0().with_animation(
            "pelican-loading-orbit",
            Animation::new(Duration::from_millis(1400)).repeat(),
            move |ring, phase| ring.child(orbit(accent, phase)),
        );
        let breathing = pelican.with_animation(
            "pelican-loading-pulse",
            Animation::new(Duration::from_millis(1800)).repeat(),
            move |pelican, phase| {
                let pulse = 0.5 - 0.5 * (phase * TAU).cos();
                pelican.size(px(whole * (0.94 + 0.06 * pulse))).opacity(0.75 + 0.25 * pulse)
            },
        );
        (turning.into_any_element(), breathing.into_any_element())
    };
    div()
        .debug_selector(|| "pelican-loading".into())
        .relative()
        .flex_shrink_0()
        .size(side)
        .flex()
        .items_center()
        .justify_center()
        .child(orbit)
        .child(pelican)
        .into_any_element()
}

fn orbit(accent: Hsla, phase: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let center = bounds.center();
            let width = (bounds.size.width * ARC).max(px(2.));
            let radius = (bounds.size.width - width) / 2.;
            let mut path = PathBuilder::stroke(width);
            for step in 0..=32 {
                let angle = phase * TAU - FRAC_PI_2 + step as f32 / 32. * PI;
                let point = center + point(radius * angle.cos(), radius * angle.sin());
                if step == 0 {
                    path.move_to(point);
                } else {
                    path.line_to(point);
                }
            }
            window.paint_quad(quad(
                bounds,
                bounds.size.width / 2.,
                transparent_black(),
                width,
                accent.opacity(0.14),
                BorderStyle::Solid,
            ));
            if let Ok(arc) = path.build() {
                window.paint_path(arc, accent);
            }
        },
    )
    .absolute()
    .inset_0()
}
