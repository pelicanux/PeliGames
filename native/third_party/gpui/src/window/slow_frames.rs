use crate::{App, Bounds, EntityId, Pixels, Task, Window};
use collections::FxHashSet;
use std::time::{Duration, Instant};

/// How often what moves without end is drawn.
pub const SLOW_FRAME: Duration = Duration::from_millis(33);

/// The drawings that the motions without end of one window asked for.
#[derive(Default)]
pub(crate) struct SlowFrames {
    views: FxHashSet<EntityId>,
    waiting: Option<(Instant, Task<()>)>,
    last: Option<Instant>,
    while_inactive: bool,
}

impl Window {
    /// Like [`Window::request_animation_frame`], about 30 times per second instead of at every frame
    /// of the screen. It is for what never stops moving. `bounds` is the place of what moves:
    /// nothing is asked while it is out of sight, or while the window is not the active one. Both
    /// draw the window again when they change, and the motion goes on.
    pub fn request_slow_frame(&mut self, bounds: Bounds<Pixels>, cx: &mut App) {
        let now = cx.background_executor().now();
        // Counted from the last one, for the time of the drawing not to be added to the interval.
        let next = self
            .slow_frames
            .last
            .map(|last| last + SLOW_FRAME)
            .filter(|next| *next > now);
        let delay = next.map_or(SLOW_FRAME, |next| next.duration_since(now));
        self.request_frame_after(delay, bounds, cx);
    }

    /// Like [`Window::request_slow_frame`], for what knows when it changes.
    pub fn request_frame_after(&mut self, delay: Duration, bounds: Bounds<Pixels>, cx: &mut App) {
        let active = self.is_window_active() || self.slow_frames.while_inactive;
        if !active || !self.content_mask().bounds.intersects(&bounds) {
            return;
        }
        let view = self.current_view();
        self.slow_frames.views.insert(view);
        let executor = cx.background_executor().clone();
        let due = executor.now() + delay;
        if self
            .slow_frames
            .waiting
            .as_ref()
            .is_some_and(|(sooner, _)| *sooner <= due)
        {
            return;
        }
        let task = self.spawn(cx, async move |cx| {
            executor.timer(delay).await;
            let _ = cx.update(|window, cx| {
                window.slow_frames.last = Some(due);
                window.slow_frames.waiting = None;
                for view in std::mem::take(&mut window.slow_frames.views) {
                    cx.notify(view);
                }
            });
        });
        self.slow_frames.waiting = Some((due, task));
    }

    /// For a window whose work is followed from another one.
    pub fn keep_moving_while_inactive(&mut self) {
        self.slow_frames.while_inactive = true;
    }
}
