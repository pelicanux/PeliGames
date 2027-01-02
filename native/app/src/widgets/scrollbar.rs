//! Shared accent pill vertical scrollbar for scroll containers and virtual lists.
use crate::widgets::palette;
use gpui::{prelude::*, *};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct ScrollbarState {
    pub scroll: ScrollHandle,
    list: Option<ListState>,
    pub hover: bool,
    /// Where the mouse and the content were when the thumb was taken.
    drag: Rc<Cell<Option<(f32, f32)>>>,
    visibility: Rc<RefCell<Visibility>>,
}

impl Default for ScrollbarState {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollbarState {
    pub fn new() -> Self {
        Self {
            scroll: ScrollHandle::new(),
            list: None,
            hover: false,
            drag: Rc::default(),
            visibility: Rc::default(),
        }
    }

    pub(crate) fn always_visible() -> Self {
        let state = Self::new();
        state.visibility.borrow_mut().always_visible = true;
        state
    }

    pub(crate) fn for_list(list: ListState) -> Self {
        Self {
            list: Some(list),
            ..Self::new()
        }
    }

    pub(crate) fn list(&self) -> Option<&ListState> {
        self.list.as_ref()
    }

    fn bounds(&self) -> Bounds<Pixels> {
        self.list
            .as_ref()
            .map_or_else(|| self.scroll.bounds(), ListState::viewport_bounds)
    }

    fn offset(&self) -> Point<Pixels> {
        self.list.as_ref().map_or_else(
            || self.scroll.offset(),
            ListState::scroll_px_offset_for_scrollbar,
        )
    }

    fn max_offset(&self) -> Size<Pixels> {
        self.list.as_ref().map_or_else(
            || self.scroll.max_offset(),
            ListState::max_offset_for_scrollbar,
        )
    }

    #[cfg(test)]
    pub(crate) fn is_revealed(&self) -> bool {
        self.visibility.borrow().shown
    }

    pub(crate) fn is_dragging(&self) -> bool {
        self.drag.get().is_some()
    }

    pub fn drag_to(&self, mouse_y: f32) {
        let Some((start_mouse_y, start_scroll_y)) = self.drag.get() else {
            return;
        };
        let Some((max_offset, travel, _, _)) = self.geometry() else {
            return;
        };
        let delta_y = mouse_y - start_mouse_y;
        let next_scroll_y =
            (start_scroll_y + delta_y * (max_offset / travel)).clamp(0.0, max_offset);
        let offset = point(px(0.), px(-next_scroll_y));
        if let Some(list) = &self.list {
            list.set_offset_from_scrollbar(offset);
        } else {
            self.scroll.set_offset(offset);
        }
    }

    pub fn geometry(&self) -> Option<(f32, f32, f32, f32)> {
        let max_offset = f32::from(self.max_offset().height);
        let viewport_h = f32::from(self.bounds().size.height);
        if max_offset <= 1.0 || viewport_h <= 24.0 {
            return None;
        }
        let track_h = (viewport_h - 24.0).max(24.0);
        let content_h = viewport_h + max_offset;
        let thumb_h = (track_h * (viewport_h / content_h)).clamp(28.0_f32.min(track_h), track_h);
        let scroll_y = (-f32::from(self.offset().y)).clamp(0.0, max_offset);
        let travel = (track_h - thumb_h).max(1.0);
        let thumb_top = 12.0 + travel * (scroll_y / max_offset);
        Some((max_offset, travel, thumb_top, thumb_h))
    }

    pub fn start_thumb_drag(&mut self, mouse_y: f32) {
        let Some((max_offset, _, _, _)) = self.geometry() else {
            return;
        };
        let current = (-f32::from(self.offset().y)).clamp(0.0, max_offset);
        if let Some(list) = &self.list {
            list.scrollbar_drag_started();
        }
        self.drag.set(Some((mouse_y, current)));
    }

    pub(crate) fn end_thumb_drag(&self) -> bool {
        let was_dragging = self.drag.take().is_some();
        if was_dragging && let Some(list) = &self.list {
            list.scrollbar_drag_ended();
        }
        was_dragging
    }
}

// Mirrors FloatingScrollbars: reveal near the edge or on scroll, retain during
// dragging, then hide after one second with a 200 ms opacity transition.
#[derive(Default)]
struct Visibility {
    always_visible: bool,
    near: bool,
    dragging: bool,
    shown: bool,
    from: f32,
    changed: Option<Instant>,
    last_offset: Option<Point<Pixels>>,
    timer: Option<Task<()>>,
}
impl Visibility {
    fn opacity(&self, now: Instant, reduced_motion: bool) -> f32 {
        if self.always_visible {
            return 1.;
        }
        if reduced_motion {
            return f32::from(self.shown);
        }
        let target = if self.shown { 1. } else { 0. };
        let t = self
            .changed
            .map(|at| now.saturating_duration_since(at).as_secs_f32() / 0.2)
            .unwrap_or(1.)
            .min(1.);
        // CSS ease: cubic-bezier(.25, .1, .25, 1).
        let mut low = 0.;
        let mut high = 1.;
        for _ in 0..12 {
            let u = (low + high) * 0.5;
            let x = 0.75 * (1. - u) * (1. - u) * u + 0.75 * (1. - u) * u * u + u * u * u;
            if x < t {
                low = u;
            } else {
                high = u;
            }
        }
        let u = (low + high) * 0.5;
        let ease = 0.3 * (1. - u) * (1. - u) * u + 3. * (1. - u) * u * u + u * u * u;
        self.from + (target - self.from) * ease
    }
    fn set_shown(&mut self, shown: bool) {
        if self.shown != shown {
            let now = Instant::now();
            self.from = self.opacity(now, false);
            self.changed = Some(now);
            self.shown = shown;
        }
    }
}
fn reveal(visibility: &Rc<RefCell<Visibility>>, entity: EntityId, cx: &App) {
    if visibility.borrow().always_visible {
        return;
    }
    visibility.borrow_mut().set_shown(true);
    let weak = Rc::downgrade(visibility);
    let timer = cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_secs(1)).await;
        if let Some(visibility) = weak.upgrade() {
            let _ = cx.update(|cx| {
                let mut state = visibility.borrow_mut();
                if !state.near && !state.dragging {
                    state.set_shown(false);
                }
                cx.notify(entity);
            });
        }
    });
    visibility.borrow_mut().timer = Some(timer);
}

/// Lets the thumb of the bar be dragged over all of `element`, which has the bar inside.
pub fn drags_thumb<V: 'static, E: InteractiveElement>(
    element: E,
    of: fn(&mut V) -> &mut ScrollbarState,
    cx: &Context<V>,
) -> E {
    element
        .on_mouse_move(cx.listener(move |view, event: &MouseMoveEvent, _, cx| {
            if of(view).is_dragging() {
                of(view).drag_to(f32::from(event.position.y));
                cx.notify();
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(move |view, _, _, cx| {
                if of(view).end_thumb_drag() {
                    cx.notify();
                }
            }),
        )
}

pub fn vertical_scrollbar<V: 'static>(
    id: impl Into<SharedString>,
    state: &ScrollbarState,
    right_inset: f32,
    on_hover: impl Fn(&mut V, bool, &mut Context<V>) + 'static,
    on_thumb_down: impl Fn(&mut V, f32, &mut Context<V>) + 'static,
    reduced_motion: bool,
    cx: &mut Context<V>,
) -> Option<AnyElement> {
    let id = id.into();
    let state = state.clone();
    let entity = cx.entity().downgrade();
    let entity_id = cx.entity_id();
    let accent = palette(cx).accent;
    Some(
        div()
            .id(id.clone())
            .debug_selector(move || id.to_string())
            .absolute()
            .top_0()
            .bottom_0()
            .right(px(right_inset))
            .w(px(6.))
            .child(
                canvas(
                    move |bounds, window, cx| {
                        // Read after the scroll host's prepaint, rather than rendering
                        // a thumb from the previous tab's stale scroll range.
                        let geometry = state.geometry();
                        if geometry.is_none() {
                            let mut visibility = state.visibility.borrow_mut();
                            visibility.shown = false;
                            visibility.from = 0.;
                            visibility.changed = None;
                            visibility.near = false;
                            visibility.dragging = false;
                            visibility.timer = None;
                        }
                        let offset = state.offset();
                        let previous = state.visibility.borrow_mut().last_offset.replace(offset);
                        if geometry.is_some() && previous.is_some_and(|previous| previous != offset)
                        {
                            reveal(&state.visibility, entity_id, cx);
                        }
                        let hitbox = geometry.map(|_| {
                            let host = state.bounds();
                            window.insert_hitbox(
                                Bounds::new(
                                    point(bounds.left() - px(11.), host.top() + px(12.)),
                                    size(px(24.), host.size.height - px(24.)),
                                ),
                                HitboxBehavior::Normal,
                            )
                        });
                        (state, geometry, hitbox)
                    },
                    move |bounds, (state, geometry, hitbox), window, _cx| {
                        let Some((_, _, top, height)) = geometry else {
                            return;
                        };
                        let host = state.bounds();
                        let left = bounds.right() - px(6.);
                        let thumb = Bounds::new(
                            point(left, host.top() + px(top)),
                            size(px(6.), px(height)),
                        );
                        let near_bounds = Bounds::new(
                            point(left - px(11.), host.top() + px(12.)),
                            size(px(24.), host.size.height - px(24.)),
                        );
                        let opacity = state
                            .visibility
                            .borrow()
                            .opacity(Instant::now(), reduced_motion);
                        if opacity > 0.001 {
                            let color = Hsla::from(rgb(accent)).opacity(
                                opacity
                                    * if thumb.contains(&window.mouse_position()) {
                                        0.8
                                    } else {
                                        0.55
                                    },
                            );
                            window.paint_quad(fill(thumb, color).corner_radii(px(3.)));
                        }
                        if !reduced_motion
                            && state
                                .visibility
                                .borrow()
                                .changed
                                .is_some_and(|at| at.elapsed() < Duration::from_millis(200))
                        {
                            window.on_next_frame(move |_, cx| cx.notify(entity_id));
                        }
                        let visibility = state.visibility.clone();
                        let hover_entity = entity.clone();
                        let hover_hitbox = hitbox.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                            if !phase.capture() {
                                return;
                            }
                            let near = near_bounds.contains(&event.position)
                                && hover_hitbox
                                    .as_ref()
                                    .is_some_and(|hit| hit.is_hovered(window));
                            if visibility.borrow().near != near {
                                visibility.borrow_mut().near = near;
                                reveal(&visibility, entity_id, cx);
                                let _ = hover_entity.update(cx, |view, cx| {
                                    on_hover(view, near, cx);
                                    cx.notify();
                                });
                            }
                        });
                        let visibility = state.visibility.clone();
                        let down_entity = entity.clone();
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                            if !phase.bubble()
                                || event.button != MouseButton::Left
                                || !hitbox.as_ref().is_some_and(|hit| hit.is_hovered(window))
                                || !thumb.contains(&event.position)
                                || visibility.borrow().opacity(Instant::now(), reduced_motion)
                                    <= 0.001
                            {
                                return;
                            }
                            visibility.borrow_mut().dragging = true;
                            reveal(&visibility, entity_id, cx);
                            let _ = down_entity.update(cx, |view, cx| {
                                on_thumb_down(view, f32::from(event.position.y), cx);
                                cx.stop_propagation();
                                cx.notify();
                            });
                        });
                        let visibility = state.visibility.clone();
                        window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
                            if phase.capture() && visibility.borrow().near {
                                visibility.borrow_mut().near = false;
                                reveal(&visibility, entity_id, cx);
                                cx.notify(entity_id);
                            }
                        });
                        // The container hears nothing of the mouse outside the window or over what
                        // covers it, so the bar follows and lets go by itself.
                        let held = state.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                            if phase.capture() && held.is_dragging() {
                                if event.pressed_button == Some(MouseButton::Left) {
                                    held.drag_to(f32::from(event.position.y));
                                } else {
                                    held.end_thumb_drag();
                                }
                                cx.notify(entity_id);
                            }
                        });
                        let visibility = state.visibility.clone();
                        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                            if phase.capture() && state.is_dragging() {
                                // After the container, which may still ask whether it was held.
                                let state = state.clone();
                                cx.defer(move |_| {
                                    state.end_thumb_drag();
                                });
                            }
                            if phase.capture() && visibility.borrow().dragging {
                                visibility.borrow_mut().dragging = false;
                                reveal(&visibility, entity_id, cx);
                                cx.notify(entity_id);
                            }
                        });
                    },
                )
                .size_full(),
            )
            .into_any_element(),
    )
}
