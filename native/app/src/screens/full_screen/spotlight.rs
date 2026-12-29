//! The picture of the game in focus behind the library.
use super::{carousel::TURN, metrics::Metrics, motion::Glide};
use gpui::{prelude::*, *};
use std::time::Instant;

/// How much of the picture is seen. The texts over it have no veil of their own.
const STRENGTH: f32 = 0.3;

#[derive(Default)]
pub(super) struct Spotlight {
    /// The pictures that are seen now, by the id of their game. More than one while they change.
    layers: Vec<(SharedString, Glide)>,
}

impl Spotlight {
    /// Turns to the game `wanted`. Until its picture is ready, the one before stays.
    pub fn show(&mut self, wanted: Option<(&SharedString, bool)>, reduced: bool, now: Instant) {
        let duration = (!reduced).then_some(TURN);
        let ready = wanted.is_none_or(|(_, ready)| ready);
        let wanted = wanted.map(|(id, _)| id);
        if let Some(id) = wanted
            && !self.layers.iter().any(|(layer, _)| layer == id)
        {
            self.layers.push((id.clone(), Glide::default()));
        }
        for (id, light) in self.layers.iter_mut().filter(|_| ready) {
            let to = if wanted == Some(id) { 1. } else { 0. };
            if light.target() != to {
                light.turn(to, duration, now);
            }
        }
        self.layers
            .retain(|(id, light)| wanted == Some(id) || light.target() > 0. || light.moving(now));
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.layers.iter().any(|(_, light)| light.moving(now))
    }

    pub fn layers(&self) -> impl Iterator<Item = &SharedString> {
        self.layers.iter().map(|(id, _)| id)
    }

    /// Covers the screen with each picture. `picture` gives the one of a game, which has the
    /// proportions of `shape` and fills its parent.
    pub fn element(
        &self,
        metrics: &Metrics,
        shape: Size<Pixels>,
        now: Instant,
        picture: impl Fn(&SharedString) -> Option<AnyElement>,
    ) -> Div {
        let (width, height) = (f32::from(shape.width), f32::from(shape.height));
        let scale = (metrics.width / width).max(metrics.height / height);
        let (width, height) = (width * scale, height * scale);
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .children(self.layers.iter().filter_map(|(id, light)| {
                let selector = format!("spotlight-{id}");
                Some(
                    div()
                        .debug_selector(move || selector)
                        .absolute()
                        .left(px((metrics.width - width) / 2.))
                        .top(px((metrics.height - height) / 2.))
                        .w(px(width))
                        .h(px(height))
                        .opacity(light.value(now) * STRENGTH)
                        .child(picture(id)?),
                )
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::{Spotlight, TURN};
    use gpui::SharedString;
    use std::time::Instant;

    #[test]
    fn pictures_cross_and_leave_nothing_behind() {
        let start = Instant::now();
        let (first, second) = (SharedString::from("a"), SharedString::from("b"));
        let mut spotlight = Spotlight::default();
        let seen = |spotlight: &Spotlight| spotlight.layers().cloned().collect::<Vec<_>>();
        spotlight.show(Some((&first, true)), true, start);
        assert!(!spotlight.moving(start), "without motion the picture is simply there");
        spotlight.show(Some((&second, false)), false, start);
        assert!(!spotlight.moving(start), "the first stays until the second is ready");
        spotlight.show(Some((&second, true)), false, start);
        assert!(spotlight.moving(start));
        assert_eq!(seen(&spotlight), [first, second.clone()]);
        spotlight.show(Some((&second, true)), false, start + TURN);
        assert_eq!(seen(&spotlight), [second]);
        spotlight.show(None, false, start + TURN);
        spotlight.show(None, false, start + TURN * 2);
        assert!(seen(&spotlight).is_empty() && !spotlight.moving(start + TURN * 2));
    }
}
