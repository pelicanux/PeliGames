//! Focus that moves in four directions, for screens used without a mouse.
//!
//! A screen describes its targets on every frame and asks where a direction leads. It keeps one
//! `FocusNav` for itself, so a layer over it neither receives its commands nor loses its place.
mod geometry;
mod ring;
pub(crate) use geometry::Direction;
pub(crate) use ring::ring;

use gpui::{Bounds, Pixels, SharedString};
use std::collections::HashMap;

/// Something that can be in focus. `area` is in the coordinates of the content of the screen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    pub id: SharedString,
    /// Neighbours of the same group come first, and each group remembers its last target.
    pub group: &'static str,
    pub area: Bounds<Pixels>,
}

#[derive(Default)]
pub(crate) struct FocusNav {
    targets: Vec<Target>,
    current: Option<Target>,
    remembered: HashMap<&'static str, SharedString>,
}

impl FocusNav {
    /// Takes the targets of this frame, in reading order. The focus starts at the first one,
    /// follows its target when the order changes and goes to the closest when it disappears.
    pub fn sync(&mut self, targets: Vec<Target>) {
        self.targets = targets;
        let index = match &self.current {
            None => 0,
            Some(current) => self.position(&current.id).unwrap_or_else(|| {
                self.closest(current, true)
                    .or_else(|| self.closest(current, false))
                    .unwrap_or(0)
            }),
        };
        self.set(index);
    }

    pub fn current(&self) -> Option<&Target> {
        self.current.as_ref()
    }

    pub fn is(&self, id: &str) -> bool {
        self.current.as_ref().is_some_and(|current| current.id == id)
    }

    pub fn has(&self, id: &str) -> bool {
        self.position(id).is_some()
    }

    pub fn focus(&mut self, id: &str) {
        if let Some(index) = self.position(id) {
            self.set(index);
        }
    }

    /// Which target of its group receives the focus that comes from another group.
    pub fn remember(&mut self, target: Target) {
        self.remembered.insert(target.group, target.id);
    }

    pub fn step(&mut self, direction: Direction) {
        let Some(current) = &self.current else {
            return;
        };
        let next = |inside: bool| {
            let candidates = self.in_group(current.group, inside);
            geometry::nearest(current.area, direction, candidates)
        };
        let index = next(true).or_else(|| {
            let index = next(false)?;
            let remembered = self.remembered.get(self.targets[index].group);
            Some(remembered.and_then(|id| self.position(id)).unwrap_or(index))
        });
        if let Some(index) = index {
            self.set(index);
        }
    }

    /// Goes through the targets in reading order.
    pub fn cycle(&mut self, backwards: bool) {
        let Some(index) = self.current.as_ref().and_then(|current| self.position(&current.id))
        else {
            return;
        };
        let last = self.targets.len() - 1;
        self.set(if backwards { index.saturating_sub(1) } else { (index + 1).min(last) });
    }

    fn set(&mut self, index: usize) {
        self.current = self.targets.get(index).cloned();
        if let Some(current) = &self.current {
            self.remembered.insert(current.group, current.id.clone());
        }
    }

    fn position(&self, id: &str) -> Option<usize> {
        self.targets.iter().position(|target| target.id == id)
    }

    fn closest(&self, to: &Target, inside: bool) -> Option<usize> {
        geometry::closest(to.area, self.in_group(to.group, inside))
    }

    fn in_group(
        &self,
        group: &'static str,
        inside: bool,
    ) -> impl Iterator<Item = (usize, Bounds<Pixels>)> {
        self.targets
            .iter()
            .enumerate()
            .filter(move |(_, target)| (target.group == group) == inside)
            .map(|(index, target)| (index, target.area))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    fn row(group: &'static str, top: f32, names: &[&str]) -> Vec<Target> {
        names
            .iter()
            .enumerate()
            .map(|(index, name)| Target {
                id: SharedString::from(name.to_string()),
                group,
                area: Bounds::new(
                    point(px(index as f32 * 110.), px(top)),
                    size(px(100.), px(100.)),
                ),
            })
            .collect()
    }

    fn screen(recents: &[&str], games: &[&str]) -> Vec<Target> {
        [row("recents", 0., recents), row("games", 200., games)].concat()
    }

    fn focused(nav: &FocusNav) -> &str {
        nav.current().map_or("", |target| target.id.as_ref())
    }

    #[test]
    fn the_first_target_starts_in_focus_and_each_group_remembers_its_last_one() {
        let mut nav = FocusNav::default();
        nav.sync(screen(&["r1", "r2"], &["g1", "g2", "g3", "g4"]));
        assert_eq!(focused(&nav), "r1");
        nav.step(Direction::Right);
        nav.step(Direction::Down);
        assert_eq!(focused(&nav), "g2", "the first visit goes to the nearest");
        nav.step(Direction::Right);
        nav.step(Direction::Right);
        nav.step(Direction::Up);
        assert_eq!(focused(&nav), "r2");
        nav.step(Direction::Down);
        assert_eq!(focused(&nav), "g4");
        nav.step(Direction::Right);
        assert_eq!(focused(&nav), "g4", "the edge holds the focus");
    }

    #[test]
    fn the_focus_follows_its_target_and_survives_its_removal() {
        let mut nav = FocusNav::default();
        nav.sync(screen(&["r1"], &["a", "b", "c"]));
        nav.focus("b");
        nav.sync(screen(&["r1"], &["b", "c", "a"]));
        assert_eq!(focused(&nav), "b", "a new order keeps the target");
        nav.sync(screen(&["r1"], &["c", "a"]));
        assert_eq!(focused(&nav), "c", "the closest in the same group");
        nav.sync(screen(&["r1"], &[]));
        assert_eq!(focused(&nav), "r1");
        nav.sync(vec![]);
        assert!(nav.current().is_none());
        nav.step(Direction::Down);
        nav.sync(screen(&[], &["z"]));
        assert_eq!(focused(&nav), "z");
    }

    #[test]
    fn reading_order_goes_through_the_groups_without_wrapping() {
        let mut nav = FocusNav::default();
        nav.sync(screen(&["r1"], &["a", "b"]));
        for expected in ["a", "b", "b"] {
            nav.cycle(false);
            assert_eq!(focused(&nav), expected);
        }
        for expected in ["a", "r1", "r1"] {
            nav.cycle(true);
            assert_eq!(focused(&nav), expected);
        }
    }
}
