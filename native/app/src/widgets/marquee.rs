//! One line that goes round when it does not fit, like the one of runningGamesIndicator.css.
use gpui::{prelude::*, *};

/// Pixels per second.
const SPEED: f32 = 28.;
/// Between the end of the text and its next turn.
const GAP: f32 = 32.;

/// How far a line of `width` has gone, or `None` when it fits in the `room`.
fn gone(width: f32, room: f32, seconds: f64) -> Option<f32> {
    (width > room + 0.5).then(|| (seconds * SPEED as f64).rem_euclid((width + GAP) as f64) as f32)
}

/// `text` with the style of where it is. `clock` is in seconds; `still` cuts it instead of moving.
pub fn marquee(text: String, clock: f64, still: bool) -> Div {
    let line = div().relative().min_w_0().overflow_hidden();
    if still {
        return line.truncate().child(text);
    }
    let moving = SharedString::from(text.clone());
    // The first one only gives the size.
    line.child(div().invisible().truncate().child(text)).child(
        canvas(
            move |bounds, window, cx| {
                let style = window.text_style();
                let size = style.font_size.to_pixels(window.rem_size());
                let runs = [style.to_run(moving.len())];
                let line = window.text_system().shape_line(moving, size, &runs, None);
                let gone = gone(line.width.into(), bounds.size.width.into(), clock);
                if gone.is_some() {
                    window.request_slow_frame(bounds, cx);
                }
                (line, gone)
            },
            |bounds, (line, gone), window, cx| {
                let turns = if gone.is_some() { 2 } else { 1 };
                let start = bounds.left() - px(gone.unwrap_or_default());
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    for turn in 0..turns {
                        let left = start + (line.width + px(GAP)) * turn as f32;
                        let origin = point(left, bounds.top());
                        let _ = line.paint(origin, bounds.size.height, window, cx);
                    }
                });
            },
        )
        .absolute()
        .inset_0(),
    )
}

#[cfg(test)]
mod tests {
    use super::gone;

    #[test]
    fn only_what_does_not_fit_moves_and_it_goes_round() {
        assert_eq!(gone(100., 100., 5.), None);
        assert_eq!(gone(108., 100., 0.), Some(0.));
        assert_eq!(gone(108., 100., 1.), Some(28.));
        assert_eq!(gone(108., 100., 5.), Some(0.), "a turn is the text and what is after it");
    }
}
