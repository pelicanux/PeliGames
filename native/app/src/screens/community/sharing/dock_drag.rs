//! Moving the floating stream by any part of it. The dock covers the window behind it, so it listens
//! to the whole window by itself while it is held.
use crate::{state::Shell, widgets::held::held};
use gpui::{prelude::*, *};

/// The least space between the dock and the edges of the window.
pub(super) const MARGIN: f32 = 12.0;
/// How far the mouse goes before a press is no longer a click.
const STILL: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
pub struct DockDrag {
    pointer: Point<Pixels>,
    right: f32,
    bottom: f32,
}

impl Shell {
    pub(super) fn hold_stream_dock(&mut self, pointer: Point<Pixels>, cx: &mut Context<Self>) {
        let place = &self.preferences.matrix;
        self.community.sharing.dock_drag = Some(DockDrag {
            pointer,
            right: place.dock_right.max(MARGIN),
            bottom: place.dock_bottom.max(MARGIN),
        });
        self.community.sharing.dock_moved = false;
        cx.notify();
    }

    pub(super) fn stream_dock_drag_listener(
        &self,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        self.community.sharing.dock_drag.map(|drag| {
            held(
                move |shell: &mut Self, pointer, window, cx| {
                    shell.move_stream_dock(drag, pointer, window, cx);
                },
                Self::release_stream_dock,
                cx,
            )
        })
    }

    fn move_stream_dock(
        &mut self,
        drag: DockDrag,
        pointer: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let room = window.viewport_size() - self.community.sharing.dock_bounds.get().size;
        let moved = pointer - drag.pointer;
        let sharing = &mut self.community.sharing;
        sharing.dock_moved |= moved.magnitude() > STILL as f64;
        if !sharing.dock_moved {
            return;
        }
        let keep = |start: f32, moved: Pixels, room: Pixels| {
            (start - f32::from(moved)).clamp(MARGIN, (f32::from(room) - MARGIN).max(MARGIN))
        };
        let place = &mut self.preferences.matrix;
        place.dock_right = keep(drag.right, moved.x, room.width);
        place.dock_bottom = keep(drag.bottom, moved.y, room.height);
        cx.notify();
    }

    fn release_stream_dock(&mut self, cx: &mut Context<Self>) {
        if self.community.sharing.dock_drag.take().is_some() {
            let _ = self.services.save_preferences(&self.preferences);
            cx.notify();
        }
    }
}
