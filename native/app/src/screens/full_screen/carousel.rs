//! The games played last, in a row that slides. The chosen one is bigger than its neighbours,
//! which stand on the same line, and is always whole on the screen.
use super::metrics::{MARGIN, Metrics};
use crate::widgets::glide::Glide;
use gpui::{Bounds, Pixels, SharedString, Size, point, px, size};
use std::time::{Duration, Instant};

/// Height of the chosen game and of the whole row.
pub(super) const HEIGHT: f32 = 240.;
const WIDTH: f32 = 460.;
const NEIGHBOUR: f32 = 0.72;
const GAP: f32 = 20.;
pub(super) const TURN: Duration = Duration::from_millis(220);

/// The size of the chosen game, also without any.
pub(super) fn chosen_size(metrics: &Metrics) -> Size<Pixels> {
    size(metrics.px(WIDTH).round(), metrics.px(HEIGHT).round())
}

/// Sizes and places of `count` games. Everything that rests is on whole pixels, to be sharp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Strip {
    count: usize,
    left: f32,
    top: f32,
    view: f32,
    gap: f32,
    chosen: (f32, f32),
    neighbour: (f32, f32),
}

impl Strip {
    pub fn new(metrics: &Metrics, count: usize, top: f32) -> Self {
        let whole = |base: f32| metrics.of(base).round();
        Self {
            count,
            left: whole(MARGIN),
            top: top.round(),
            view: metrics.content_width(),
            gap: whole(GAP),
            chosen: (whole(WIDTH), whole(HEIGHT)),
            neighbour: (whole(WIDTH * NEIGHBOUR), whole(HEIGHT * NEIGHBOUR)),
        }
    }

    /// Where the game at `index` is while the chosen place is `place`, which between two games
    /// is a fraction, and the row has moved by `slide`. The length of the row never changes.
    pub fn area(&self, index: usize, place: f32, slide: f32) -> Bounds<Pixels> {
        let index = index as f32;
        let growth = (1. - (index - place).abs()).max(0.);
        let grown = |(chosen, neighbour): (f32, f32)| neighbour + (chosen - neighbour) * growth;
        let width = grown((self.chosen.0, self.neighbour.0));
        let height = grown((self.chosen.1, self.neighbour.1));
        // What the games before this one have grown, all together.
        let pushed = (index - place).clamp(0., 1.) * (self.chosen.0 - self.neighbour.0);
        let left = index * (self.neighbour.0 + self.gap) + pushed - slide;
        Bounds::new(
            point(px(self.left + left), px(self.top + self.chosen.1 - height)),
            size(px(width), px(height)),
        )
    }

    /// The slide with the game at `index` chosen: the same step between any two games, from the
    /// start of the row to its end.
    pub fn slide(&self, index: usize) -> f32 {
        let steps = self.count.saturating_sub(1).max(1) as f32;
        (self.hidden() * index as f32 / steps).round()
    }

    /// The slide closest to `slide` that shows the whole game at `index` when it is chosen.
    fn reveal(&self, index: usize, slide: f32) -> f32 {
        let left = index as f32 * (self.neighbour.0 + self.gap);
        let right = left + self.chosen.0;
        slide.max((right - self.view).ceil()).min(left)
    }

    /// How much of the row does not fit on the screen.
    fn hidden(&self) -> f32 {
        let neighbours = self.count.saturating_sub(1) as f32 * (self.neighbour.0 + self.gap);
        (neighbours + self.chosen.0 - self.view).max(0.)
    }
}

/// Which game is chosen and the movement towards it. It stays chosen while the focus is
/// somewhere else.
#[derive(Default)]
pub(super) struct Carousel {
    strip: Option<Strip>,
    chosen: Option<SharedString>,
    place: Glide,
    slide: Glide,
}

impl Carousel {
    pub fn chosen(&self) -> Option<&SharedString> {
        self.chosen.as_ref()
    }

    /// Chooses the game at `index`. A new size, or a game that only changed places, is not a
    /// movement. With `pointed` the game is under the mouse and the row moves only if part of it
    /// is hidden: otherwise the mouse would end over another one.
    pub fn choose(
        &mut self,
        strip: Strip,
        index: usize,
        id: &SharedString,
        pointed: bool,
        duration: Option<Duration>,
        now: Instant,
    ) {
        let resized = self.strip.replace(strip) != Some(strip);
        let chosen = self.chosen.as_ref() == Some(id);
        if chosen && !resized && self.place.target() == index as f32 {
            return;
        }
        let slide = if pointed && !resized {
            strip.reveal(index, self.slide.target())
        } else {
            strip.slide(index)
        };
        let duration = duration.filter(|_| !resized && !chosen);
        self.chosen = Some(id.clone());
        self.place.turn(index as f32, duration, now);
        self.slide.turn(slide, duration, now);
    }

    /// Where the game at `index` is drawn now.
    pub fn area(&self, index: usize, now: Instant) -> Option<Bounds<Pixels>> {
        let strip = self.strip?;
        Some(strip.area(index, self.place.value(now), self.slide.value(now)))
    }

    /// Where the game at `index` is when nothing moves.
    pub fn resting(&self, index: usize) -> Option<Bounds<Pixels>> {
        let strip = self.strip?;
        Some(strip.area(index, self.place.target(), self.slide.target()))
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.place.moving(now) || self.slide.moving(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [(f32, f32); 5] =
        [(1280., 800.), (1920., 1080.), (960., 640.), (800., 600.), (3440., 1440.)];

    fn strip((width, height): (f32, f32), count: usize) -> Strip {
        Strip::new(&Metrics::new(size(px(width), px(height))), count, 44.)
    }

    #[test]
    fn the_chosen_game_is_bigger_and_whole_on_every_screen() {
        for screen in SCREENS {
            for count in 1..=12 {
                let strip = strip(screen, count);
                for chosen in 0..count {
                    let area = |index| strip.area(index, chosen as f32, strip.slide(chosen));
                    let big = area(chosen);
                    assert_eq!(
                        big.size,
                        chosen_size(&Metrics::new(size(px(screen.0), px(screen.1))))
                    );
                    assert!(f32::from(big.left()) >= strip.left, "{screen:?} {chosen}/{count}");
                    assert!(f32::from(big.right()) <= strip.left + strip.view + 0.5);
                    for index in (0..count).filter(|index| *index != chosen) {
                        assert!(area(index).size.width < big.size.width * 0.75);
                        assert_eq!(area(index).bottom(), big.bottom());
                    }
                }
            }
        }
    }

    #[test]
    fn four_games_do_not_fit_and_every_step_slides_the_row() {
        for screen in &SCREENS[..3] {
            let strip = strip(*screen, 4);
            assert!(strip.hidden() > 0., "{screen:?}");
            assert!((1..4).all(|index| strip.slide(index) > strip.slide(index - 1)));
        }
        assert_eq!(strip(SCREENS[0], 2).slide(1), 0., "what fits does not slide");
    }

    #[test]
    fn neighbours_never_overlap_nor_open_a_gap_on_the_way() {
        let strip = strip(SCREENS[0], 6);
        for step in 0..=50 {
            let place = step as f32 / 10.;
            for index in 1..6 {
                let gap = strip.area(index, place, 90.).left()
                    - strip.area(index - 1, place, 90.).right();
                assert!((f32::from(gap) - strip.gap).abs() < 0.01, "{place}: {gap:?}");
            }
        }
    }

    #[test]
    fn what_the_mouse_chooses_stays_under_it() {
        let strip = strip(SCREENS[0], 6);
        for (before, after) in [(1, 2), (2, 1), (1, 3)] {
            let slide = strip.slide(before);
            let pointed = strip.area(after, before as f32, slide);
            let grown = strip.area(after, after as f32, strip.reveal(after, slide));
            let seen = strip.left + strip.view;
            assert!(grown.left() <= pointed.left().max(px(strip.left)));
            assert!(grown.right() >= pointed.right().min(px(seen)) - px(0.5));
        }
    }
}
