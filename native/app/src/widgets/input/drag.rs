//! Selecting with the mouse, which goes on past the edges of the field and brings the text along.
use super::TextInput;
use gpui::{prelude::*, *};
use std::time::Duration;

const STEP: Duration = Duration::from_millis(30);
/// The most that the text moves in one step, however far the mouse is.
const FASTEST: Pixels = px(26.);

#[derive(Default)]
pub(super) struct Drag {
    pub active: bool,
    pointer: Point<Pixels>,
    pulling: Option<Task<()>>,
}

impl TextInput {
    /// Listens to the whole window while there is a selection being made.
    pub(super) fn drag_listener(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let field = cx.entity().downgrade();
        self.drag.active.then(|| {
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture {
                            let _ = field.update(cx, |field, cx| field.drag_to(event, cx));
                        }
                    });
                },
            )
            .absolute()
            .size_0()
        })
    }

    fn drag_to(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !event.dragging() {
            self.drag = Drag::default();
            return cx.notify();
        }
        self.drag.pointer = event.position;
        self.select_to(self.index_for_mouse_position(event.position), cx);
        if self.drag.pulling.is_none() && self.pull().is_some() {
            self.drag.pulling = Some(cx.spawn(async move |field, cx| {
                loop {
                    cx.background_executor().timer(STEP).await;
                    let goes_on = field.update(cx, |field, cx| {
                        let place = field.pull();
                        match place {
                            Some(place) => {
                                field.select_to(field.index_for_mouse_position(place), cx)
                            }
                            None => field.drag.pulling = None,
                        }
                        place.is_some()
                    });
                    if !goes_on.unwrap_or(false) {
                        break;
                    }
                }
            }));
        }
    }

    /// Where the selection goes next while the mouse is past an edge.
    fn pull(&self) -> Option<Point<Pixels>> {
        let bounds = self.last_bounds.filter(|_| self.drag.active && self.lines.is_none())?;
        let x = self.drag.pointer.x;
        (x < bounds.left() || x > bounds.right()).then(|| {
            let x = x.clamp(bounds.left() - FASTEST, bounds.right() + FASTEST);
            point(x, bounds.center().y)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{STEP, TextInput};
    use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px, size};

    #[gpui::test]
    fn the_text_follows_a_selection_that_leaves_the_field(cx: &mut TestAppContext) {
        let (field, cx) = cx.add_window_view(|_, cx| TextInput::new("", cx));
        cx.simulate_resize(size(px(160.), px(60.)));
        field.update(cx, |field, cx| field.set_content("/home/someone/Games/".repeat(8), cx));
        cx.run_until_parked();
        let end = field.read_with(cx, |field, _| field.content.len());
        let selected = |cx: &mut VisualTestContext| {
            field.read_with(cx, |field, _| (field.selected_range.clone(), field.scroll_x))
        };
        let start = point(px(40.), px(20.));
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        cx.simulate_mouse_move(point(px(400.), px(300.)), MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        let (first, _) = selected(cx);
        assert!(first.end < end, "it goes little by little");
        for _ in 0..200 {
            cx.executor().advance_clock(STEP);
            cx.run_until_parked();
        }
        let (all, scrolled) = selected(cx);
        assert_eq!(all.end, end);
        assert!(scrolled > px(0.));
        cx.simulate_mouse_up(point(px(400.), px(300.)), MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(start, None, Modifiers::default());
        cx.run_until_parked();
        assert_eq!(selected(cx).0, all, "nothing changes after the button is released");
    }
}
