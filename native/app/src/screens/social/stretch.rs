//! How wide the panel is: as the person stretches it by its edge and, with a post open, as much
//! as it may be.
use super::*;

/// The least that the edge can be brought to, and what the panel is until it is stretched.
const LEAST: f32 = 380.;
pub(super) const WIDTH: f32 = 430.;
/// The most, and what is always left of the window beside it.
const MOST: f32 = 1280.;
const LEFT: f32 = 96.;
/// A post that is only a text does not need more than this.
const WORDS: f32 = 700.;
const HANDLE: f32 = 10.;
const SPREAD: Duration = Duration::from_millis(340);

/// The widths of the panel now, in pixels of the window.
#[derive(Clone, Copy)]
pub(super) struct Widths {
    /// Of the lists.
    pub list: f32,
    /// Of an open post.
    pub post: f32,
    /// Of the panel, on its way from one to the other.
    pub now: f32,
}

impl Widths {
    pub fn of(view: f32, scale: f32, chosen: Option<f32>, words: bool, spread: f32) -> Self {
        let most = (view - LEFT * scale).min(MOST * scale).max(LEAST * scale).min(view);
        let least = (LEAST * scale).min(most);
        let list = (chosen.unwrap_or(WIDTH) * scale).clamp(least, most);
        let post = if words { list.max((WORDS * scale).min(most)) } else { most };
        Self { list, post, now: list + (post - list) * spread }
    }
}

impl Social {
    /// Goes to the width of an open post or back from it.
    pub(super) fn spread_out(&mut self, open: bool, cx: &App) {
        let now = cx.background_executor().now();
        let to = f32::from(u8::from(open));
        self.spread.turn(to, (!self.still).then_some(SPREAD), now);
    }

    /// The edge of the panel, which stretches it.
    pub(super) fn edge(&self, on_left: bool, look: Look, cx: &Context<Self>) -> impl IntoElement {
        let accent = look.accent;
        let held = self.stretching.is_some();
        div()
            .id("social-edge")
            .debug_selector(|| "social-edge".into())
            .group("social-edge")
            .occlude()
            .absolute()
            .top_0()
            .bottom_0()
            .w(px(HANDLE))
            .map(|d| if on_left { d.right_0() } else { d.left_0() })
            .cursor(CursorStyle::ResizeLeftRight)
            .flex()
            .items_center()
            .when(on_left, |d| d.justify_end())
            .child(
                div()
                    .h(look.px(54.))
                    .w(px(4.))
                    .rounded_full()
                    .bg(if held { accent } else { look.muted.opacity(0.35) })
                    .group_hover("social-edge", move |d| d.bg(accent)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, event: &MouseDownEvent, window, cx| {
                    if event.click_count == 2 {
                        s.stretching = None;
                        cx.emit(Event::Width(None));
                    } else {
                        s.stretching = Some(s.reach(event.position.x, on_left, look, window));
                    }
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
    }

    /// The width that brings the edge to `x`, without the scale of the interface.
    fn reach(&self, x: Pixels, on_left: bool, look: Look, window: &Window) -> f32 {
        let view = window.viewport_size().width;
        let width = f32::from(if on_left { x } else { view - x }) / look.scale;
        let most = Widths::of(f32::from(view), look.scale, None, false, 1.).post / look.scale;
        width.clamp(LEAST.min(most), most)
    }

    /// Follows the mouse over the whole window while the edge is held.
    pub(super) fn stretcher(
        &self,
        on_left: bool,
        look: Look,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement> {
        self.stretching?;
        let release = |s: &mut Self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>| {
            if let Some(width) = s.stretching.take() {
                cx.emit(Event::Width(Some(width)));
                cx.notify();
            }
        };
        Some(
            div()
                .id("social-stretching")
                .occlude()
                .absolute()
                .inset_0()
                .cursor(CursorStyle::ResizeLeftRight)
                .on_mouse_move(cx.listener(move |s, event: &MouseMoveEvent, window, cx| {
                    s.stretching = Some(s.reach(event.position.x, on_left, look, window));
                    cx.notify();
                }))
                .on_mouse_up(MouseButton::Left, cx.listener(release))
                .on_mouse_up_out(MouseButton::Left, cx.listener(release)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Widths;

    #[test]
    fn the_panel_stretches_up_to_the_width_of_an_open_post() {
        let of = |chosen, words, spread| Widths::of(1280., 1., chosen, words, spread);
        let closed = of(None, false, 0.);
        assert_eq!((closed.list, closed.now, closed.post), (430., 430., 1184.));
        assert_eq!(of(None, false, 1.).now, 1184.);
        assert_eq!(of(Some(5000.), false, 0.).now, 1184.);
        assert_eq!(of(Some(10.), false, 0.).now, 380.);
        assert_eq!(of(None, true, 1.).now, 700.);
        assert_eq!(of(Some(900.), true, 1.).now, 900., "it does not shrink to open");
        let tiny = Widths::of(300., 1., None, false, 1.);
        assert_eq!((tiny.list, tiny.now), (300., 300.));
    }
}
