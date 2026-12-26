//! Same eight hit targets as WindowResizeHandles.tsx / App.css 1486–1497.
use gpui::{prelude::*, *};
pub fn resize_handles(window: &Window) -> Vec<AnyElement> {
    if window.is_maximized() {
        return vec![];
    }
    let edges = [
        ResizeEdge::Top,
        ResizeEdge::Bottom,
        ResizeEdge::Left,
        ResizeEdge::Right,
        ResizeEdge::TopLeft,
        ResizeEdge::TopRight,
        ResizeEdge::BottomLeft,
        ResizeEdge::BottomRight,
    ];
    edges
        .into_iter()
        .enumerate()
        .map(|(i, edge)| {
            let corner = i >= 4;
            let cursor = match edge {
                ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
                ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
                ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
                _ => CursorStyle::ResizeUpRightDownLeft,
            };
            let mut handle = div().id(("window-resize", i)).absolute().cursor(cursor);
            handle = match edge {
                ResizeEdge::Top => handle.top_0().left(px(12.)).right(px(12.)).h(px(7.)),
                ResizeEdge::Bottom => handle.bottom_0().left(px(12.)).right(px(12.)).h(px(5.)),
                ResizeEdge::Left => handle.left_0().top(px(12.)).bottom(px(12.)).w(px(5.)),
                ResizeEdge::Right => handle.right_0().top(px(12.)).bottom(px(12.)).w(px(5.)),
                ResizeEdge::TopLeft => handle.top_0().left_0(),
                ResizeEdge::TopRight => handle.top_0().right_0(),
                ResizeEdge::BottomLeft => handle.bottom_0().left_0(),
                ResizeEdge::BottomRight => handle.bottom_0().right_0(),
            };
            handle
                .when(corner, |b| b.size(px(12.)))
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    window.start_window_resize(edge);
                })
                .into_any_element()
        })
        .collect()
}
