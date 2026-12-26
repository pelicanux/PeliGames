//! Horizontal tab dragging and finite neighbor displacement; no free-floating vertical drag.
use super::workspace::Tab;
use gpui::{prelude::*, *};
use std::{
    cell::Cell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub(super) struct TabDrag {
    pub tab: Tab,
    pub request: Arc<()>,
    pub source: Rc<Cell<Bounds<Pixels>>>,
    pub rail: Rc<Cell<Bounds<Pixels>>>,
    pub home: Rc<Cell<Bounds<Pixels>>>,
    start: Rc<Cell<Bounds<Pixels>>>,
    grab: Rc<Cell<Point<Pixels>>>,
}
impl TabDrag {
    pub fn new(
        tab: Tab,
        request: Arc<()>,
        _label: String,
        source: Rc<Cell<Bounds<Pixels>>>,
        rail: Rc<Cell<Bounds<Pixels>>>,
        home: Rc<Cell<Bounds<Pixels>>>,
    ) -> Self {
        Self {
            tab,
            request,
            source,
            rail,
            home,
            start: Default::default(),
            grab: Default::default(),
        }
    }
    pub fn begin(&self, grab: Point<Pixels>) {
        self.start.set(self.source.get());
        self.grab.set(grab);
    }
    pub fn bounds(&self, pointer: Point<Pixels>) -> Bounds<Pixels> {
        let start = self.start.get();
        let minimum = self.home.get().right() + px(6.);
        let maximum = (self.rail.get().right() - start.size.width).max(minimum);
        Bounds::new(
            point(
                (pointer.x - self.grab.get().x).clamp(minimum, maximum),
                start.top(),
            ),
            start.size,
        )
    }
}
impl Render for TabDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // GPUI's global drag overlay follows the pointer outside all parent clips.
        // The visible tab is painted by the rail itself; this payload draws nothing.
        div().size(px(0.))
    }
}

#[derive(Default)]
pub(super) struct RailMotion {
    offsets: Vec<(Tab, f32)>,
    started: Option<Instant>,
}
impl RailMotion {
    const DURATION: Duration = Duration::from_millis(140);
    pub fn moving(&self) -> bool {
        self.started
            .is_some_and(|time| time.elapsed() < Self::DURATION)
    }
    pub fn offset(&self, tab: &Tab) -> f32 {
        let t = self
            .started
            .map(|start| (start.elapsed().as_secs_f32() / Self::DURATION.as_secs_f32()).min(1.))
            .unwrap_or(1.);
        self.offsets
            .iter()
            .find(|(id, _)| id == tab)
            .map(|(_, offset)| offset * (1. - t).powi(3))
            .unwrap_or(0.)
    }
    pub fn retarget(
        &mut self,
        before: &[(Tab, Bounds<Pixels>)],
        after: &[Tab],
        source: &Tab,
        reduced: bool,
    ) {
        if reduced || before.is_empty() {
            self.offsets.clear();
            self.started = None;
            return;
        }
        let mut left = before[0].1.left();
        let mut offsets = Vec::new();
        for tab in after {
            let Some((_, old)) = before.iter().find(|(id, _)| id == tab) else {
                continue;
            };
            if tab != source {
                offsets.push((tab.clone(), f32::from(old.left() - left) + self.offset(tab)));
            }
            left += old.size.width + px(6.);
        }
        self.offsets = offsets;
        self.started = Some(Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::{Arc, Cell, Rc, Tab, TabDrag};
    use crate::navigation::GameTab;
    use gpui::{Bounds, point, px, size};
    #[test]
    fn preview_stays_horizontal_and_inside_the_rail() {
        let bounds = |x, y, w, h| Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
        let drag = TabDrag::new(
            Tab::Core(GameTab::Options),
            Arc::new(()),
            "Options".into(),
            Rc::new(Cell::new(bounds(150., 50., 120., 38.))),
            Rc::new(Cell::new(bounds(20., 47., 600., 49.))),
            Rc::new(Cell::new(bounds(20., 50., 100., 38.))),
        );
        drag.begin(point(px(30.), px(10.)));
        for y in [-500., 50., 900.] {
            let left = drag.bounds(point(px(-1000.), px(y)));
            let right = drag.bounds(point(px(2000.), px(y)));
            assert_eq!(left.top(), px(50.));
            assert_eq!(right.top(), px(50.));
            assert_eq!(left.left(), px(126.));
            assert_eq!(right.right(), px(620.));
        }
    }
}
