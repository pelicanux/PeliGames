//! Quick-play and execution status shared by portrait covers and recent banners.
use super::*;
use crate::widgets::{icons::icon_colored, neon};
pub(crate) fn status_badge(key: &str, label: String, scale: f32, cx: &App) -> Div {
    let accent = Hsla::from(rgb(match key {
        "preparing" | "loading" | "starting" => 0xee6675,
        "stopping" => 0xf0a54d,
        _ => palette(cx).accent,
    }));
    let running = key == "running";
    div()
        .min_w_0()
        .max_w_full()
        .flex()
        .items_center()
        .gap(px(5. * scale))
        .px(px(7. * scale))
        .py(px(3. * scale))
        .rounded(px(6. * scale))
        .border_1()
        .border_color(accent.opacity(0.5))
        .bg(if running { accent } else { rgba(0x0a0e18e0).into() })
        .text_size(px(10. * scale))
        .line_height(px(12. * scale))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if running { on(accent) } else { white().blend(accent.opacity(0.38)) })
        .child(
            div()
                .size(px(5. * scale))
                .flex_shrink_0()
                .rounded_full()
                .bg(if running { on(accent) } else { accent }),
        )
        .child(div().min_w_0().truncate().child(label))
}

/// The badge in the middle of a cover: the point that a tilted cover turns around.
pub(crate) fn in_the_middle(badge: Div) -> Div {
    div().absolute().inset_0().px(px(6.)).flex().items_center().justify_center().child(badge)
}

/// The ink that is read over `color`.
fn on(color: Hsla) -> Hsla {
    let color = Rgba::from(color);
    let light = 0.299 * color.r + 0.587 * color.g + 0.114 * color.b > 0.5;
    if light { rgb(0x0a0e18).into() } else { white() }
}

pub(super) fn quick_play(
    index: usize,
    recent: bool,
    active: bool,
    stopping: bool,
    opacity: f32,
    scale: f32,
    scene_offset: Option<(f32, f32)>,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let id = format!("{}-play-{index}", if recent { "recent" } else { "library" });
    let selector = id.clone();
    let bg = if active { 0xef4444 } else { 0x1fd39a };
    let shadow_color = if active { 0xef444466 } else { 0x1fd39a66 };
    let fg = if active { 0xffffff } else { 0x04130d };
    let drawing = if active {
        "library-stop"
    } else {
        "library-play"
    };
    let opacity = if active {
        if stopping { 0.68 } else { 1. }
    } else {
        opacity.clamp(0., 1.)
    };
    let circle = if recent { 40. } else { 38. };
    let target = if recent { circle } else { 56. };
    let inset = (if recent { 14. } else { 8. }) - (target - circle) * 0.5;
    let (dx, dy) = scene_offset.unwrap_or_default();
    div()
        .id(SharedString::from(id))
        .debug_selector(move || selector.clone())
        .focusable()
        .absolute()
        .right(px(inset * scale - dx))
        .bottom(px(inset * scale - dy))
        .size(px(target * scale))
        .when(opacity > 0.01, |d| d.cursor_pointer())
        .flex()
        .items_center()
        .justify_center()
        .when(scene_offset.is_none() && opacity > 0.01, |target| {
            if !active && neon::active(cx) {
                return target.child(
                    neon::play_key(circle * scale, opacity)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon_colored(drawing, rgb(neon::PLAY_INK)).size(px(18. * scale))),
                );
            }
            target.child(
                div()
                    .size(px(circle * scale))
                    .rounded_full()
                    .bg(rgb(bg))
                    .opacity(opacity)
                    .shadow(vec![BoxShadow {
                        color: rgba(shadow_color).into(),
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(16. * scale),
                        spread_radius: px(0.),
                    }])
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon_colored(drawing, rgb(fg)).size(px(18. * scale))),
            )
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |s, _, _, cx| {
            s.start_game_at(index, cx);
            cx.stop_propagation();
        }))
        .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
            if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                s.start_game_at(index, cx);
                cx.stop_propagation();
            }
        }))
        .into_any_element()
}
