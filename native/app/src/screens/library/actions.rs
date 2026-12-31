//! Quick-play and execution status shared by portrait covers and recent banners.
use super::*;
use crate::widgets::{icons::icon_colored, neon};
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

/// The key over the console that holds the cover, which closes its game.
pub(super) fn stop_key(
    index: usize,
    label: String,
    room: Size<Pixels>,
    cx: &mut Context<Shell>,
) -> impl IntoElement + use<> {
    let part = |of: f32| room.width * of;
    let key = div()
        .id(SharedString::from(format!("library-play-{index}")))
        .debug_selector(move || format!("library-play-{index}"))
        .focusable()
        .h(part(0.19))
        .px(part(0.07))
        .flex()
        .items_center()
        .gap(part(0.045))
        .rounded(part(0.04))
        .border(part(0.012))
        .border_color(rgb(0x16141f))
        .bg(rgb(0xd8323c))
        .hover(|d| d.bg(rgb(0xef4444)))
        .cursor_pointer()
        .text_color(white())
        .font_family(crate::widgets::typography::RETRO)
        .text_size(part(0.14))
        .line_height(part(0.16))
        .child(div().size(part(0.06)).flex_shrink_0().bg(white()))
        .child(label.to_uppercase())
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |s, event: &ClickEvent, _, cx| {
            // The keyboard already answered when the key went down.
            if matches!(event, ClickEvent::Mouse(_)) {
                s.start_game_at(index, cx);
            }
            cx.stop_propagation();
        }))
        .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, cx| {
            if ["enter", "space"].contains(&event.keystroke.key.as_str()) {
                s.start_game_at(index, cx);
                cx.stop_propagation();
            }
        }));
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom(console::Console::key_bottom(room))
        .flex()
        .justify_center()
        .child(key)
}
