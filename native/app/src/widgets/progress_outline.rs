//! Progress as a line around a button: it leaves the middle of the top edge and goes clockwise
//! until it closes. Without a known end, a piece of it goes around.
use gpui::{AbsoluteLength, Bounds, Hsla, PathBuilder, Pixels, Point, canvas, point, prelude::*, px};
use std::{
    f32::consts::FRAC_PI_2,
    time::{Duration, Instant},
};

const STROKE: f32 = 2.;
const CORNER_STEPS: usize = 8;
/// How long the line takes to reach a new value.
const GLIDE: Duration = Duration::from_millis(300);
/// One turn of the piece that goes around, and how much of the outline it covers.
const TURN: Duration = Duration::from_millis(1800);
const PIECE: f32 = 0.22;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Progress {
    /// From 0 to 1, going from one value to the other since that moment.
    Known { from: f32, to: f32, since: Instant },
    Unknown { since: Instant },
}

impl Progress {
    /// Where the line begins and how much it covers, and whether it is still moving.
    fn line(self, now: Instant) -> (f32, f32, bool) {
        match self {
            Self::Known { from, to, since } => {
                let time = now.duration_since(since).as_secs_f32() / GLIDE.as_secs_f32();
                let eased = 1. - (1. - time.min(1.)).powi(3);
                (0., from + (to - from) * eased, time < 1. && from != to)
            }
            Self::Unknown { since } => {
                let turns = now.duration_since(since).as_secs_f32() / TURN.as_secs_f32();
                (turns.fract(), PIECE, true)
            }
        }
    }

    pub fn shown(self, now: Instant) -> f32 {
        self.line(now).1
    }
}

/// Covers its parent, whose corners have this `radius`. With `still` nothing moves: the line jumps
/// to its value, and work without a known end has a pale outline.
pub fn progress_outline(
    progress: Progress,
    radius: impl Into<AbsoluteLength>,
    color: impl Into<Hsla>,
    still: bool,
) -> impl IntoElement {
    let (color, radius) = (color.into(), radius.into());
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (start, length, moving) = match progress {
                Progress::Known { to, .. } if still => (0., to, false),
                Progress::Unknown { .. } if still => (0., 1., false),
                moving => moving.line(Instant::now()),
            };
            if moving && window.content_mask().bounds.intersects(&bounds) {
                window.request_animation_frame();
            }
            let pale = still && matches!(progress, Progress::Unknown { .. });
            let outline = Outline::new(bounds, f32::from(radius.to_pixels(window.rem_size())));
            let mut points = outline.piece(start, length.clamp(0., 1.)).into_iter();
            let Some(first) = points.next() else {
                return;
            };
            let mut path = PathBuilder::stroke(px(STROKE));
            path.move_to(first);
            points.for_each(|point| path.line_to(point));
            if let Ok(path) = path.build() {
                window.paint_path(path, color.opacity(if pale { 0.45 } else { 1. }));
            }
        },
    )
    // Over the border of the parent.
    .absolute()
    .inset(px(-1.))
}

/// The middle of the stroke, as points and how far each one is from the start.
struct Outline {
    points: Vec<(f32, Point<Pixels>)>,
}

impl Outline {
    fn new(bounds: Bounds<Pixels>, radius: f32) -> Self {
        let bounds = bounds.inset(px(STROKE / 2.));
        let half = f32::from(bounds.size.width.min(bounds.size.height)) / 2.;
        let radius = (radius - STROKE / 2.).clamp(0., half.max(0.));
        let (left, right) = (bounds.left() + px(radius), bounds.right() - px(radius));
        let (top, bottom) = (bounds.top() + px(radius), bounds.bottom() - px(radius));
        let start = point(bounds.center().x, bounds.top());
        let mut outline = Self {
            points: vec![(0., start)],
        };
        let corners = [(right, top), (right, bottom), (left, bottom), (left, top)];
        for (corner, (x, y)) in corners.into_iter().enumerate() {
            for step in 0..=CORNER_STEPS {
                let turn = corner as f32 - 1. + step as f32 / CORNER_STEPS as f32;
                let (sin, cos) = (turn * FRAC_PI_2).sin_cos();
                outline.add(point(x + px(radius * cos), y + px(radius * sin)));
            }
        }
        outline.add(start);
        outline
    }

    fn add(&mut self, point: Point<Pixels>) {
        let (distance, last) = self.points[self.points.len() - 1];
        let step = (point - last).magnitude() as f32;
        self.points.push((distance + step, point));
    }

    fn length(&self) -> f32 {
        self.points[self.points.len() - 1].0
    }

    /// `start` and `length` are fractions of the outline. The piece can pass over its start.
    fn piece(&self, start: f32, length: f32) -> Vec<Point<Pixels>> {
        let (from, to) = (start * self.length(), (start + length) * self.length());
        if to <= from {
            return Vec::new();
        }
        let mut piece = vec![self.at(from)];
        for turn in [0., self.length()] {
            let inside = self.points.iter().map(|(distance, point)| (distance + turn, *point));
            let inside = inside.filter(|(distance, _)| *distance > from && *distance < to);
            piece.extend(inside.map(|(_, point)| point));
        }
        piece.push(self.at(to));
        piece
    }

    fn at(&self, distance: f32) -> Point<Pixels> {
        let distance = if distance > self.length() { distance - self.length() } else { distance };
        let next = self.points.iter().position(|(own, _)| *own >= distance);
        let next = next.unwrap_or(self.points.len() - 1).max(1);
        let ((before, from), (after, to)) = (self.points[next - 1], self.points[next]);
        let part = if after > before { (distance - before) / (after - before) } else { 0. };
        from + (to - from) * part
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    fn outline() -> Outline {
        // The stroke is centered 1 px inside: 100 × 40, with corners of 7.
        Outline::new(Bounds::new(point(px(0.), px(0.)), size(px(102.), px(42.))), 8.)
    }

    fn near(a: Point<Pixels>, x: f32, y: f32) -> bool {
        (f32::from(a.x) - x).abs() < 0.6 && (f32::from(a.y) - y).abs() < 0.6
    }

    #[test]
    fn the_line_goes_clockwise_from_the_top_and_closes() {
        let outline = outline();
        let expected = 2. * (100. + 40.) - 8. * 7. + std::f32::consts::TAU * 7.;
        assert!((outline.length() - expected).abs() < 0.5);
        assert!(outline.piece(0., 0.).is_empty());
        let first = outline.piece(0., 0.1);
        assert!(first[first.len() - 1].x > px(51.));
        let half = outline.piece(0., 0.5);
        assert!(near(half[half.len() - 1], 51., 41.));
        let whole = outline.piece(0., 1.);
        assert!(near(whole[0], 51., 1.) && near(whole[whole.len() - 1], 51., 1.));
    }

    #[test]
    fn a_piece_passes_over_the_start() {
        let piece = outline().piece(0.9, 0.2);
        assert!(piece.iter().any(|own| near(*own, 51., 1.)));
        assert!(piece[0].x < px(51.) && piece[piece.len() - 1].x > px(51.));
    }

    #[test]
    fn a_new_value_is_reached_smoothly() {
        let since = Instant::now();
        let progress = Progress::Known { from: 0.2, to: 0.6, since };
        assert_eq!(progress.shown(since), 0.2);
        let middle = progress.shown(since + GLIDE / 2);
        assert!(middle > 0.4 && middle < 0.6);
        assert_eq!(progress.line(since + GLIDE), (0., 0.6, false));
    }
}
