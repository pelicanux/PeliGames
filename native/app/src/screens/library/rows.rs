//! Which rows of the collection are near enough to be seen. The other games only keep their place.
use super::*;
use std::{cell::Cell, rc::Rc};

/// How far out of the window a row is already drawn.
const NEAR: f32 = 400.;

/// The place of the collection in the window when it is not scrolled, as it was last drawn.
#[derive(Clone, Default)]
pub(super) struct Place(Rc<Cell<f32>>);

impl Place {
    /// Notes where the collection is, inside of it. `used` is where it was taken to be when its
    /// rows were chosen: too far from it, they are chosen again.
    pub(super) fn follow(
        &self,
        used: f32,
        scroll: Option<&ScrollHandle>,
    ) -> impl IntoElement + use<> {
        let (place, scroll) = (self.0.clone(), scroll.cloned());
        canvas(
            move |bounds, window, cx| {
                let top = f32::from(bounds.top());
                place.set(top - scrolled(scroll.as_ref()));
                if (top - used).abs() > NEAR / 2. {
                    let view = window.current_view();
                    cx.defer(move |cx| cx.notify(view));
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    pub(super) fn top(&self, scroll: Option<&ScrollHandle>) -> f32 {
        self.0.get() + scrolled(scroll)
    }
}

fn scrolled(scroll: Option<&ScrollHandle>) -> f32 {
    scroll.map_or(0., |scroll| scroll.offset().y.into())
}

pub(super) struct Rows {
    /// The top of the first one, in the window.
    pub(super) top: f32,
    pub(super) height: f32,
    pub(super) gap: f32,
    pub(super) columns: usize,
}

impl Rows {
    /// Whether the game in this `position` can be seen in a window with this `height`.
    pub(super) fn near(&self, position: usize, height: f32) -> bool {
        let row = (position / self.columns) as f32;
        let top = self.top + row * (self.height + self.gap);
        top + self.height > -NEAR && top < height + NEAR
    }
}

#[cfg(test)]
mod tests {
    use super::Rows;

    #[test]
    fn only_the_rows_around_the_window_are_near() {
        let near = |top, columns| {
            let rows = Rows {
                top,
                height: 90.,
                gap: 10.,
                columns,
            };
            let near: Vec<_> = (0..1_000).filter(|index| rows.near(*index, 600.)).collect();
            (near[0], near[near.len() - 1] + 1)
        };
        assert_eq!(near(0., 1), (0, 10));
        assert_eq!(near(0., 5), (0, 50));
        assert_eq!(near(-5_000., 1), (46, 60));
        assert_eq!(near(-5_000., 5), (230, 300));
    }
}
