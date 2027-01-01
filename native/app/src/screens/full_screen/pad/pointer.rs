//! The pointer that a stick moves over the screens of the window. It exists only inside the
//! launcher: the events go straight to its window and the cursor of the desktop stays still.
use super::{super::metrics::Metrics, FullScreen, send};
use crate::widgets::{icons::icon_colored, palette};
use gpui::{prelude::*, *};
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_millis(8);
/// Speed with a stick pushed all the way, for each second and before the scale of the screen.
const SPEED: f32 = 1_300.;
const SCROLL: f32 = 1_600.;
const SIZE: f32 = 30.;
/// Where the tip is in the drawing, from its corner.
const TIP: f32 = 3. / 32.;

#[derive(Default)]
pub(in super::super) struct Pointer {
    /// Kept while hidden, so that it comes back where it was.
    position: Option<Point<Pixels>>,
    shown: bool,
    down: bool,
    motion: Option<Task<()>>,
}

impl Pointer {
    pub fn is_shown(&self) -> bool {
        self.shown
    }

    /// Where it is, while it is shown.
    pub fn place(&self) -> Option<Point<Pixels>> {
        self.position.filter(|_| self.shown)
    }

    pub fn hide(&mut self) {
        self.shown = false;
        self.motion = None;
    }
}

impl FullScreen {
    pub(in super::super) fn show_pointer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pad.in_use = true;
        self.mouse_only = false;
        let screen = window.viewport_size();
        let pointer = &mut self.pad.pointer;
        pointer.shown = true;
        let middle = point(screen.width / 2., screen.height / 2.);
        let position = pointer.position.get_or_insert(middle);
        // The window may be smaller than when the pointer was last seen.
        *position = position.clamp(&Point::default(), &point(screen.width, screen.height));
        self.pointer_moved(window, cx);
    }

    /// Moves and scrolls for as long as a stick is pushed.
    pub(super) fn drive_pointer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sticks = self.pad.sticks;
        let pushed = sticks.left.motion() != (0., 0.) || sticks.right.motion() != (0., 0.);
        if !pushed || self.pad.pointer.motion.is_some() {
            return;
        }
        if !self.pad.pointer.shown {
            self.show_pointer(window, cx);
        }
        let mut last = cx.background_executor().now();
        self.pad.pointer.motion = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(FRAME).await;
                let goes_on = this.update_in(cx, |s, window, cx| {
                    let now: Instant = cx.background_executor().now();
                    // A pause of the interface must not become a jump.
                    let elapsed = now.saturating_duration_since(last).min(4 * FRAME);
                    last = now;
                    s.advance_pointer(elapsed.as_secs_f32(), window, cx)
                });
                if !goes_on.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    fn advance_pointer(
        &mut self,
        seconds: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let (left, right) = (self.pad.sticks.left.motion(), self.pad.sticks.right.motion());
        if !self.over_page() || (left, right) == ((0., 0.), (0., 0.)) {
            self.pad.pointer.motion = None;
            return false;
        }
        let screen = window.viewport_size();
        let scale = Metrics::new(screen).scale;
        if left != (0., 0.)
            && let Some(position) = &mut self.pad.pointer.position
        {
            let step = SPEED * scale * seconds;
            let moved = *position + point(px(left.0 * step), px(left.1 * step));
            // The far edges are outside of the window.
            let edge = point(screen.width - px(1.), screen.height - px(1.));
            *position = moved.clamp(&Point::default(), &edge);
            self.pointer_moved(window, cx);
        }
        if right != (0., 0.)
            && let Some(position) = self.pad.pointer.position
        {
            let step = -SCROLL * scale * seconds;
            let event = PlatformInput::ScrollWheel(ScrollWheelEvent {
                position,
                delta: ScrollDelta::Pixels(point(px(right.0 * step), px(right.1 * step))),
                ..Default::default()
            });
            self.send_mouse(event, window, cx);
        }
        cx.notify();
        true
    }

    fn pointer_moved(&self, window: &Window, cx: &mut Context<Self>) {
        let pointer = &self.pad.pointer;
        if let Some(position) = pointer.position {
            let event = PlatformInput::MouseMove(MouseMoveEvent {
                position,
                pressed_button: pointer.down.then_some(MouseButton::Left),
                modifiers: Default::default(),
            });
            self.send_mouse(event, window, cx);
        }
    }

    pub(super) fn pointer_down(&mut self, window: &Window, cx: &mut Context<Self>) {
        if let Some(position) = self.pad.pointer.position {
            self.pad.pointer.down = true;
            let event = PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: 1,
                first_mouse: false,
            });
            self.send_mouse(event, window, cx);
        }
    }

    pub(super) fn pointer_up(&mut self, window: &Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.pad.pointer.down)
            && let Some(position) = self.pad.pointer.position
        {
            let event = PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: 1,
            });
            self.send_mouse(event, window, cx);
        }
    }

    fn send_mouse(&self, event: PlatformInput, window: &Window, cx: &mut Context<Self>) {
        send(&cx.entity(), window, cx, move |window, cx| {
            window.dispatch_event(event, cx);
        });
    }

    /// Notices the real mouse and hides its cursor while the one of the controller is shown.
    pub(in super::super) fn mouse_watch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let screen = cx.entity();
        let hidden = self.pad.pointer.shown;
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                if hidden {
                    window.set_window_cursor_style(CursorStyle::None);
                }
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        screen.update(cx, |screen, cx| screen.mouse_used(event.position, cx));
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }

    pub(in super::super) fn pointer_layer(&self, metrics: &Metrics, cx: &App) -> Option<Deferred> {
        let pointer = &self.pad.pointer;
        let position = pointer.position.filter(|_| pointer.shown && self.over_page())?;
        let size = metrics.px(SIZE);
        let ink = if pointer.down { rgb(palette(cx).accent) } else { rgb(0xffffff) };
        let arrow = |name, ink: Rgba| icon_colored(name, ink).absolute().inset_0().size(size);
        // Over the menus and dialogs of the page too.
        let drawing =
            div()
                .debug_selector(|| "full-screen-pointer".into())
                .absolute()
                .left(position.x - size * TIP)
                .top(position.y - size * TIP)
                .size(size)
                .child(arrow("pad-pointer-edge", rgb(0x101010)))
                .child(arrow("pad-pointer", ink));
        Some(deferred(drawing).with_priority(usize::MAX))
    }
}
