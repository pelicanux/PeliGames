//! The window grows with its content, up to the tallest step, and shrinks back.
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};

pub(super) const INITIAL: Size<Pixels> = size(px(560.), px(340.));
pub(super) const MINIMUM: Size<Pixels> = size(px(480.), px(260.));
const TALLEST: f32 = 720.;
pub(super) const TITLEBAR: f32 = 50.;
pub(super) const BODY_TOP: f32 = 18.;
/// Window border above the title bar and space below the content.
const AROUND: f32 = 1. + 22.;

fn height_for(content: f32) -> f32 {
    (TITLEBAR + BODY_TOP + content + AROUND)
        .ceil()
        .clamp(f32::from(MINIMUM.height), TALLEST)
}

#[derive(Default)]
pub(super) struct Follower {
    /// Asked last. A window manager that keeps its own size is not asked again.
    requested: Rc<Cell<f32>>,
}

impl Follower {
    /// Placed inside the content, measures it in every frame.
    pub fn measure(&self) -> impl IntoElement + use<> {
        let requested = self.requested.clone();
        canvas(
            move |bounds, window, _| {
                let height = height_for(f32::from(bounds.size.height));
                if requested.replace(height) == height {
                    return;
                }
                window.on_next_frame(move |window, _| {
                    let current = window.viewport_size();
                    if (f32::from(current.height) - height).abs() > 1. {
                        window.resize(size(current.width, px(height)));
                    }
                });
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }
}

#[cfg(test)]
mod tests {
    use super::height_for;

    #[core::prelude::v1::test]
    fn the_height_follows_the_content_between_its_limits() {
        assert_eq!(height_for(10.), 260.);
        assert_eq!(height_for(300.2), 392.);
        assert_eq!(height_for(2000.), 720.);
    }
}
