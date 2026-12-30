//! Where an emoji is chosen: the kinds in a row and, under them, the emojis of one kind.
mod list;

use super::{
    palette,
    scrollbar::{ScrollbarState, vertical_scrollbar},
};
use gpui::{prelude::*, *};
use list::GROUPS;

/// The side of the place of an emoji, and how much is seen without scrolling.
const PLACE: f32 = 34.;
const HEIGHT: f32 = 188.;

type Pick = Box<dyn Fn(&str, &mut Window, &mut App)>;

pub struct EmojiPicker {
    group: usize,
    scroll: ScrollbarState,
    pub scale: f32,
    pick: Pick,
}

impl EmojiPicker {
    pub fn new(pick: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        Self { group: 0, scroll: ScrollbarState::new(), scale: 1., pick: Box::new(pick) }
    }

    fn place(&self, id: String, emoji: &'static str, cx: &App) -> Stateful<Div> {
        let accent = Hsla::from(rgb(palette(cx).accent));
        let selector = id.clone();
        div()
            .id(SharedString::from(id))
            .debug_selector(move || selector)
            .flex_shrink_0()
            .size(px(PLACE * self.scale))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8. * self.scale))
            .cursor_pointer()
            .hover(move |d| d.bg(accent.opacity(0.22)))
            .child(emoji)
    }
}

impl Render for EmojiPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let kinds = GROUPS.iter().enumerate().map(|(index, (emoji, _))| {
            let chosen = index == self.group;
            self.place(format!("emoji-kind-{index}"), emoji, cx)
                .when(chosen, |d| d.bg(accent.opacity(0.18)))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.group = index;
                    s.scroll.scroll.set_offset(Point::default());
                    cx.notify();
                }))
        });
        let emojis = GROUPS[self.group].1.split_whitespace().enumerate().map(|(index, emoji)| {
            self.place(format!("emoji-{index}"), emoji, cx)
                .on_click(cx.listener(move |s, _, window, cx| (s.pick)(emoji, window, cx)))
        });
        let (kinds, emojis): (Vec<_>, Vec<_>) = (kinds.collect(), emojis.collect());
        let bar = vertical_scrollbar(
            "emoji-scroll",
            &self.scroll,
            0.,
            |s: &mut Self, hover, _| s.scroll.hover = hover,
            |s, y, _| s.scroll.start_thumb_drag(y),
            false,
            cx,
        );
        div()
            .debug_selector(|| "emoji-picker".into())
            .w_full()
            .text_size(px(20. * self.scale))
            .line_height(px(26. * self.scale))
            .on_mouse_move(cx.listener(|s, event: &MouseMoveEvent, _, cx| {
                if s.scroll.drag.is_some() {
                    s.scroll.drag_to(f32::from(event.position.y));
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, _| s.scroll.drag = None))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .pb(px(6. * self.scale))
                    .mb(px(6. * self.scale))
                    .border_b_1()
                    .border_color(colors.line)
                    .children(kinds),
            )
            .child(
                div()
                    .relative()
                    .child(
                        div()
                            .id("emoji-list")
                            .h(px(HEIGHT * self.scale))
                            .pr(px(10.))
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll.scroll)
                            .child(div().flex().flex_wrap().children(emojis)),
                    )
                    .children(bar),
            )
    }
}
