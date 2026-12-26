//! Same clipped, paused and fading subtitle motion as NavSubtitle.tsx.
use gpui::{prelude::*, *};
use std::time::Instant;
pub fn subtitle(
    text: String,
    hover: bool,
    keyboard: bool,
    focus: FocusHandle,
    started: Instant,
    reduce: bool,
) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            let style = window.text_style();
            let font_size = px(12.);
            let run = TextRun {
                len: text.len(),
                font: style.font(),
                color: style.color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line = window.text_system().shape_line(
                text.clone().into(),
                font_size,
                &[run.clone()],
                None,
            );
            let distance = (f32::from(line.width).ceil() - f32::from(bounds.size.width)).max(0.);
            let active = hover || (keyboard && focus.is_focused(window));
            let (offset, alpha) = if active && !reduce {
                peligames_desktop::nav_hover::subtitle_pan(
                    distance,
                    started.elapsed().as_secs_f64(),
                )
            } else {
                (0., 1.)
            };
            if active && !reduce && distance > 1. {
                window.request_animation_frame();
            }
            let line = if alpha == 1. {
                line
            } else {
                window.text_system().shape_line(
                    text.into(),
                    font_size,
                    &[TextRun {
                        color: run.color.opacity(alpha),
                        ..run
                    }],
                    None,
                )
            };
            (line, offset)
        },
        |bounds, (line, offset), window, cx| {
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                if let Err(error) = line.paint(
                    bounds.origin + point(px(offset), px(0.)),
                    px(17.),
                    window,
                    cx,
                ) {
                    eprintln!("Sidebar subtitle: {error}");
                }
            });
        },
    )
    .w_full()
    .h(px(17.))
}
