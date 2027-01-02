//! The button of something in progress: the line goes around it and what is happening is inside.
use super::{
    button_frame, palette,
    progress_outline::{Progress, progress_outline},
    transfer,
};
use gpui::{prelude::*, *};

/// Its corners are the ones of every button. With `still` nothing moves.
pub(crate) fn progress_button(
    cx: &App,
    id: impl Into<SharedString>,
    label: String,
    progress: Progress,
    still: bool,
) -> Stateful<Div> {
    let id = id.into();
    let accent = Hsla::from(rgb(palette(cx).accent));
    // Has no height and keeps the width while the text changes.
    let widest = div().h(px(0.)).overflow_hidden().whitespace_nowrap().child(transfer::WIDEST);
    button_frame(cx, id.clone())
        .debug_selector(move || id.to_string())
        .relative()
        .bg(accent.opacity(0.1))
        .border_color(accent.opacity(0.22))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_default()
        .child(div().flex().flex_col().items_center().child(widest).child(label))
        .child(progress_outline(progress, rems(0.5), accent, still))
}
