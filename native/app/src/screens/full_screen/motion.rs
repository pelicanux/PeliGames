//! Short movements between two resting places.
use std::time::{Duration, Instant};

/// A value on its way to `to`. It depends only on the time that has passed, never on how many
/// frames were drawn, and slows down without a long tail: close to the end, a slow movement would
/// advance in steps of a whole pixel.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Glide {
    from: f32,
    to: f32,
    start: Option<(Instant, Duration)>,
}

impl Glide {
    pub fn at(place: f32) -> Self {
        Self { from: place, to: place, start: None }
    }

    pub fn between(from: f32, to: f32, duration: Duration, now: Instant) -> Self {
        Self { from, to, start: Some((now, duration)) }
    }

    /// Turns to `to` from wherever it is now, or goes there at once without a `duration`.
    pub fn turn(&mut self, to: f32, duration: Option<Duration>, now: Instant) {
        *self = match duration {
            Some(duration) => Self::between(self.value(now), to, duration, now),
            None => Self::at(to),
        };
    }

    /// Where it ends.
    pub fn target(&self) -> f32 {
        self.to
    }

    pub fn value(&self, now: Instant) -> f32 {
        let left = self.left(now);
        self.to + (self.from - self.to) * left * left * left
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.from != self.to && self.left(now) > 0.
    }

    fn left(&self, now: Instant) -> f32 {
        self.start.map_or(0., |(start, duration)| {
            let elapsed = now.saturating_duration_since(start).as_secs_f32();
            1. - (elapsed / duration.as_secs_f32()).min(1.)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DURATION: Duration = Duration::from_millis(200);

    #[test]
    fn it_ends_exactly_at_the_target_and_turns_without_jumping() {
        let start = Instant::now();
        let at = |milliseconds| start + Duration::from_millis(milliseconds);
        let mut glide = Glide::between(0., 100., DURATION, start);
        assert_eq!(glide.value(start), 0.);
        let middle = glide.value(at(80));
        assert!(glide.moving(at(80)) && middle > 60. && middle < 100.);
        glide.turn(0., Some(DURATION), at(80));
        assert_eq!(glide.value(at(80)), middle);
        assert_eq!(glide.value(at(280)), 0.);
        assert!(!glide.moving(at(280)));
        glide.turn(50., None, at(280));
        assert_eq!((glide.value(at(280)), glide.moving(at(280))), (50., false));
    }
}
