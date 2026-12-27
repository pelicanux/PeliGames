//! DownloadProgressRing.tsx: a determinate ring that fills clockwise from the top.
use gpui::{prelude::*, *};
use std::f32::consts::{FRAC_PI_2, TAU};

const STEPS: f32 = 64.;

pub fn progress_ring(percent: u64, diameter: f32, color: impl Into<Hsla>) -> AnyElement {
    let color = color.into();
    let filled = percent.min(100) as f32 / 100.;
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            // The drawing is 28 units wide, with a radius of 12.
            let unit = bounds.size.width / 28.;
            for (fraction, color) in [(1., color.opacity(0.18)), (filled, color)] {
                if fraction <= 0. {
                    continue;
                }
                let mut path = PathBuilder::stroke(unit * 1.8);
                let steps = (STEPS * fraction).ceil();
                for step in 0..=steps as usize {
                    let angle = fraction * TAU * step as f32 / steps - FRAC_PI_2;
                    let at =
                        bounds.center() + point(unit * 12. * angle.cos(), unit * 12. * angle.sin());
                    if step == 0 {
                        path.move_to(at);
                    } else {
                        path.line_to(at);
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .size(px(diameter))
    .flex_shrink_0()
    .into_any_element()
}
