//! Something that is held with the mouse and follows it over the whole window, also over what
//! covers it, until the button is released wherever that is.
use gpui::{prelude::*, *};
use std::rc::Rc;

/// Listens to the window while it is drawn, which is while the thing is held.
pub fn held<T: 'static>(
    moved: impl Fn(&mut T, Point<Pixels>, &mut Window, &mut Context<T>) + 'static,
    released: impl Fn(&mut T, &mut Context<T>) + 'static,
    cx: &Context<T>,
) -> Canvas<()> {
    let owner = cx.entity().downgrade();
    let released = Rc::new(released);
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let (moving, let_go) = (owner.clone(), released.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    let _ = moving.update(cx, |owner, cx| {
                        if event.dragging() {
                            moved(owner, event.position, window, cx);
                        } else {
                            // The button was released before this was drawn or outside the window.
                            let_go(owner, cx);
                        }
                    });
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    let _ = owner.update(cx, |owner, cx| released(owner, cx));
                }
            });
        },
    )
    .absolute()
    .size_0()
}
