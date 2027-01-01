//! The community banner above the featured add-ons: each one is a cartridge of the same console.
mod scene;
mod television;

use super::*;
use crate::widgets::typography::RETRO;
use scene::Scene;
use std::time::Duration;

/// How long each banner stays.
pub(super) const ROTATION: Duration = Duration::from_secs(5);
/// How long it still stays after the mouse leaves it.
const AFTER_MOUSE: Duration = Duration::from_secs(2);
const HEIGHT: f32 = 160.;
const RADIUS: f32 = 18.;

pub(super) const BANNERS: [(&str, &str, u32); 4] = [
    ("discord", "hub-discord", 0xaaa4ff),
    ("matrix", "matrix", 0x78dfb9),
    ("support", "library-heart-filled", 0xffb199),
    ("members", "hub-bolt", 0xffd98a),
];

impl Shell {
    pub(super) fn hub_banner(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let index = self.hub.banner;
        let (id, mark, tint) = BANNERS[index];
        let accent = Hsla::from(rgb(tint));
        let still = self.preferences.reduce_motion;
        let scene = Scene::new(width, if still { None } else { Some(self.motion_time()) });
        let key = scene::key(index);
        let mut copy = div()
            .relative()
            .w(px(scene.words()))
            .px(px(if width < 760. { 16. } else { 26. }))
            .py(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(10.4))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(accent)
                    .child(icon(cx, mark).size(px(16.)).text_color(accent))
                    .child(self.ht(&format!("banner_{id}_label"))),
            )
            .child(
                div()
                    .mt(px(6.))
                    .font_family(RETRO)
                    .text_size(px((scene.words() * 0.058).clamp(22., 33.)))
                    .line_height(relative(0.95))
                    .truncate()
                    .text_color(rgb(0xffffff))
                    .child(self.ht(&format!("banner_{id}_title"))),
            )
            .child(
                div()
                    .mt(px(5.))
                    .mb(px(10.))
                    .line_clamp(2)
                    .text_ellipsis()
                    .text_size(px(11.68))
                    .line_height(relative(1.5))
                    .text_color(rgb(0xd1d5e2))
                    .child(self.ht(&format!("banner_{id}_description"))),
            );
        let action = self
            .hub_control(
                "hub-banner-action".into(),
                self.ht(&format!("banner_{id}_action")),
                Action::Visit(index),
                cx,
            )
            .h(px(30.))
            .px(px(12.))
            .rounded(px(9.))
            .text_size(px(11.2))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(0xffffff))
            .border_color(accent.opacity(0.4))
            .bg(key);
        let mut actions = div().flex().flex_wrap().gap(px(8.)).child(action);
        if index == 3 {
            actions = actions.child(
                self.hub_control(
                    "hub-banner-boost".into(),
                    self.ht("banner_members_boost"),
                    Action::Boost,
                    cx,
                )
                .h(px(30.))
                .px(px(12.))
                .rounded(px(9.))
                .text_size(px(11.2))
                .text_color(rgb(0xffffff))
                .bg(accent.opacity(0.18)),
            );
        }
        copy = copy.child(actions);
        let pages = div()
            .mr(px(2.))
            .flex()
            .gap(px(2.))
            .children((0..BANNERS.len()).map(|i| {
                self.hub_control(
                    format!("hub-banner-page-{i}"),
                    String::new(),
                    Action::Banner(i),
                    cx,
                )
                .w(px(22.))
                .h(px(16.))
                .px_0()
                .border_0()
                .bg(transparent_black())
                .child(
                    div()
                        .h(px(5.))
                        .w(px(if i == index { 16. } else { 5. }))
                        .rounded_full()
                        .bg(if i == index {
                            accent
                        } else {
                            rgba(0xffffff40).into()
                        }),
                )
            }));
        let controls = div()
            .absolute()
            .right(px(14.))
            .bottom(px(10.))
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(6.))
            .rounded_full()
            .bg(rgba(0x050810a0))
            .child(pages)
            .child(
                self.hub_icon(
                    "hub-banner-previous".into(),
                    "hub-left",
                    self.ht("banner_previous"),
                    Action::Move(-1),
                    cx,
                )
                .rounded_full(),
            )
            .child(
                self.hub_icon(
                    "hub-banner-pause".into(),
                    if self.hub.paused {
                        "details-play"
                    } else {
                        "hub-pause"
                    },
                    self.ht(if self.hub.paused {
                        "banner_play"
                    } else {
                        "banner_pause"
                    }),
                    Action::Pause,
                    cx,
                )
                .size(px(24.))
                .rounded_full(),
            )
            .child(
                self.hub_icon(
                    "hub-banner-next".into(),
                    "hub-right",
                    self.ht("banner_next"),
                    Action::Move(1),
                    cx,
                )
                .rounded_full(),
            );
        div()
            .id("addon-hub-banner")
            .debug_selector(|| "addon-hub-banner".into())
            .relative()
            .flex()
            .items_center()
            .h(px(HEIGHT))
            .flex_shrink_0()
            .rounded(px(RADIUS))
            .overflow_hidden()
            .clip_corners()
            .border_1()
            .border_color(palette(cx).line)
            .bg(rgb(0x080b14))
            .track_focus(&self.hub.banner_focus)
            .on_hover(cx.listener(|s, hovered, window, cx| {
                s.hub.hovered = *hovered;
                let now = Instant::now();
                s.hub.banner_since = now.checked_sub(ROTATION - AFTER_MOUSE).unwrap_or(now);
                // What was clicked does not hold the banner after the mouse is gone.
                if !hovered && s.hub.banner_focus.contains_focused(window, cx) {
                    window.blur();
                }
                cx.notify();
            }))
            .child(div().absolute().inset_0().with_animation(
                ("hub-banner-art", self.hub.banner_transition),
                Animation::new(scene::CHANGE),
                {
                    let before = self.hub.previous_banner;
                    move |art, t| art.child(scene.draw(index, before, if still { 1. } else { t }))
                },
            ))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(palette(cx).line),
            )
            .child(copy.with_animation(
                ("hub-banner-copy", self.hub.banner_transition),
                Animation::new(Duration::from_millis(300)),
                move |copy, t| copy.opacity(if still { 1. } else { 0.65 + 0.35 * t }),
            ))
            .child(controls)
            .into_any_element()
    }
}
