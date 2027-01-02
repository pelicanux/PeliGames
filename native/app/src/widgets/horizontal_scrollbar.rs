//! Horizontal companion to the vertical overlay scrollbar, for bounded participant strips.
use super::palette;
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};

/// Where the mouse took the bar and what was scrolled then.
pub type Drag = Rc<Cell<Option<(f32, f32)>>>;

/// It is seen with the mouse near it or, when `kept`, always that there is more to see.
pub fn horizontal_scrollbar<V: 'static>(
    id: &'static str,
    scroll: &ScrollHandle,
    drag: Drag,
    kept: bool,
    cx: &mut Context<V>,
) -> AnyElement {
    let scroll = scroll.clone();
    let entity = cx.entity_id();
    let accent = palette(cx).accent;
    div()
        .id(id)
        .debug_selector(move || id.into())
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(px(7.))
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let viewport = f32::from(scroll.bounds().size.width);
                    let maximum = f32::from(scroll.max_offset().width);
                    if maximum <= 1. || viewport <= 1. {
                        drag.set(None);
                        return;
                    }
                    let width = f32::from(bounds.size.width);
                    let thumb =
                        (width * viewport / (viewport + maximum)).clamp(28_f32.min(width), width);
                    let travel = (width - thumb).max(1.);
                    let offset = (-f32::from(scroll.offset().x)).clamp(0., maximum);
                    let thumb_bounds = Bounds::new(
                        point(bounds.left() + px(travel * offset / maximum), bounds.top()),
                        size(px(thumb), px(5.)),
                    );
                    // One that is always there does not take the clicks of what is over it.
                    let above = px(if kept { 0. } else { 13. });
                    let near = Bounds::new(
                        point(bounds.left(), bounds.top() - above),
                        size(bounds.size.width, px(7.) + above),
                    );
                    if kept || near.contains(&window.mouse_position()) || drag.get().is_some() {
                        window.paint_quad(
                            fill(thumb_bounds, Hsla::from(rgb(accent)).opacity(0.65))
                                .corner_radii(px(3.)),
                        );
                    }
                    let was_near = Cell::new(near.contains(&window.mouse_position()));
                    let (move_scroll, move_drag) = (scroll.clone(), drag.clone());
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        if let Some((start, initial)) = move_drag.get() {
                            let next = (initial
                                + (f32::from(event.position.x) - start) * maximum / travel)
                                .clamp(0., maximum);
                            let old = move_scroll.offset();
                            move_scroll.set_offset(point(px(-next), old.y));
                            cx.notify(entity);
                        } else {
                            let is_near = near.contains(&event.position);
                            if was_near.replace(is_near) != is_near {
                                cx.notify(entity);
                            }
                        }
                    });
                    let (down_scroll, down_drag) = (scroll.clone(), drag.clone());
                    window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
                        if phase == DispatchPhase::Bubble
                            && event.button == MouseButton::Left
                            && near.contains(&event.position)
                        {
                            if thumb_bounds.contains(&event.position) {
                                down_drag.set(Some((f32::from(event.position.x), offset)));
                            } else {
                                let next = ((f32::from(event.position.x - bounds.left())
                                    - thumb / 2.)
                                    / travel
                                    * maximum)
                                    .clamp(0., maximum);
                                let old = down_scroll.offset();
                                down_scroll.set_offset(point(px(-next), old.y));
                            }
                            cx.stop_propagation();
                            cx.notify(entity);
                        }
                    });
                    let up_drag = drag.clone();
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                        if phase == DispatchPhase::Bubble
                            && event.button == MouseButton::Left
                            && up_drag.replace(None).is_some()
                        {
                            cx.notify(entity);
                        }
                    });
                },
            )
            .size_full(),
        )
        .into_any_element()
}
