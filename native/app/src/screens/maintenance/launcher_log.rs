//! Launcher log viewer. The toolbar stays in place while the output scrolls.
use crate::{
    screens::library::logs::{LogTone, log_line_tone, strip_ansi},
    state::Shell,
    widgets::{
        dialog, palette,
        scrollbar::{ScrollbarState, vertical_scrollbar},
    },
};
use gpui::{prelude::*, *};
use std::time::Duration;

pub(in crate::screens) struct State {
    pub(in crate::screens) open: bool,
    pub(in crate::screens) scroll: ScrollbarState,
    content: Option<Result<String, String>>,
    material: dialog::Material,
    task: Option<Task<()>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: false,
            scroll: ScrollbarState::always_visible(),
            content: None,
            material: Default::default(),
            task: None,
        }
    }
}

impl Shell {
    pub(super) fn open_launcher_log(&mut self, cx: &mut Context<Self>) {
        if !self.maintenance.log.open {
            self.maintenance
                .log
                .scroll
                .scroll
                .set_offset(point(px(0.), px(0.)));
        }
        self.maintenance.log.open = true;
        let host = self.services.clone();
        self.maintenance.log.task = Some(cx.spawn(async move |this, cx| {
            loop {
                let host = host.clone();
                let content = cx
                    .background_executor()
                    .spawn(async move { host.launcher_log() })
                    .await;
                if this
                    .update(cx, |s, cx| {
                        let log = &mut s.maintenance.log;
                        if log.content.as_ref() != Some(&content) {
                            log.content = Some(content);
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(3)).await;
            }
        }));
        cx.notify();
    }

    pub(in crate::screens) fn close_launcher_log(&mut self, cx: &mut Context<Self>) {
        let log = &mut self.maintenance.log;
        log.open = false;
        log.task = None;
        log.content = None;
        log.scroll.end_thumb_drag();
        cx.notify();
    }

    pub(super) fn launcher_log_layer(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let label = |key| self.i18n.section("preferences", key);
        let words = |key| self.i18n.section("native-maintenance", key);
        let log = &self.maintenance.log;
        let path = self.services.launcher_log_path();
        let (output, available) = match log.content.as_ref() {
            None => (label("loadingLogs"), false),
            Some(Ok(text)) if text.is_empty() => (label("emptyLogs"), false),
            Some(Ok(text)) => (strip_ansi(text), true),
            Some(Err(message)) => (message.clone(), false),
        };
        let scrollbar = vertical_scrollbar(
            "launcher-log-scrollbar",
            &log.scroll,
            2.,
            |s, hover, _| s.maintenance.log.scroll.hover = hover,
            |s, y, _| s.maintenance.log.scroll.start_thumb_drag(y),
            self.preferences.reduce_motion,
            cx,
        );
        let description = div()
            .text_size(px(12.))
            .text_color(rgb(p.muted))
            .child(label("launcherLogDescription"));
        div()
            .absolute()
            .inset_0()
            .occlude()
            .p(px(20.))
            .bg(rgba(0x00000090))
            .backdrop_blur(dialog::backdrop_blur(cx))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    s.close_launcher_log(cx);
                    cx.stop_propagation();
                }),
            )
            // This layer covers the window, so the thumb is followed from here.
            .on_mouse_move(cx.listener(|s, event: &MouseMoveEvent, _, cx| {
                let scroll = &s.maintenance.log.scroll;
                if scroll.drag.is_some() {
                    scroll.drag_to(f32::from(event.position.y));
                    cx.notify();
                }
            }))
            .capture_any_mouse_up(cx.listener(|s, event: &MouseUpEvent, _, cx| {
                if event.button == MouseButton::Left && s.maintenance.log.scroll.end_thumb_drag() {
                    cx.notify();
                }
            }))
            .child(
                div()
                    .id("launcher-log-dialog")
                    .debug_selector(|| "launcher-log-dialog".into())
                    .relative()
                    .w(px(900.))
                    .max_w_full()
                    .h(px(720.))
                    .max_h_full()
                    .rounded(px(22.))
                    .border_1()
                    .border_color(p.line)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .text_color(rgb(p.text))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(log.material.layer(p))
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .px(px(20.))
                            .py(px(13.))
                            .border_b_1()
                            .border_color(p.line)
                            .child(dialog::title(
                                label("launcherLogs"),
                                self.preferences.scale,
                                p.accent,
                            ))
                            .child(
                                dialog::form::close_button(cx, "log-close", false)
                                    .on_click(cx.listener(|s, _, _, cx| s.close_launcher_log(cx))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .gap(px(10.))
                            .p(px(18.))
                            .child(
                                div()
                                    .flex()
                                    .flex_shrink_0()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(160.))
                                            .px(px(10.))
                                            .py(px(7.))
                                            .rounded(px(8.))
                                            .bg(p.card2)
                                            .text_size(px(12.))
                                            .font_family("monospace")
                                            .text_ellipsis()
                                            .child(path.display().to_string()),
                                    )
                                    .child(
                                        dialog::form::action(
                                            cx,
                                            "log-refresh",
                                            "repair",
                                            words("refresh"),
                                            false,
                                            false,
                                        )
                                        .on_click(
                                            cx.listener(|s, _, _, cx| s.open_launcher_log(cx)),
                                        ),
                                    )
                                    .child(
                                        dialog::form::action(
                                            cx,
                                            "log-folder",
                                            "folder",
                                            words("open_folder"),
                                            false,
                                            false,
                                        )
                                        .on_click(
                                            cx.listener(|s, _, _, cx| {
                                                cx.reveal_path(&s.services.launcher_log_path());
                                            }),
                                        ),
                                    ),
                            )
                            .child(description)
                            .child(
                                div()
                                    .relative()
                                    .flex()
                                    .flex_1()
                                    .min_h_0()
                                    .rounded(px(14.))
                                    .border_1()
                                    .border_color(p.line)
                                    .bg(rgb(p.surface))
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .id("maintenance-log-output")
                                            .track_scroll(&log.scroll.scroll)
                                            .overflow_y_scroll()
                                            .flex_1()
                                            .min_w_0()
                                            .px(px(14.))
                                            .pb(px(12.))
                                            .pt(px(if available { 44. } else { 12. }))
                                            .pr(px(24.))
                                            .font_family("monospace")
                                            .text_size(px(12.))
                                            .line_height(px(19.))
                                            .child(log_text(
                                                output,
                                                log.content.as_ref().is_some_and(Result::is_err),
                                            )),
                                    )
                                    .when(available, |d| {
                                        d.child(
                                            dialog::form::action(
                                                cx,
                                                "log-copy",
                                                "library-copy",
                                                words("copy"),
                                                false,
                                                false,
                                            )
                                            .absolute()
                                            .top(px(8.))
                                            .right(px(18.))
                                            .on_click(
                                                cx.listener(|s, _, _, cx| {
                                                    if let Some(Ok(text)) =
                                                        &s.maintenance.log.content
                                                    {
                                                        cx.write_to_clipboard(
                                                            ClipboardItem::new_string(text.clone()),
                                                        );
                                                    }
                                                }),
                                            ),
                                        )
                                    })
                                    .children(scrollbar),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(p.muted))
                                    .child(words("launcher_log_footer")),
                            ),
                    ),
            )
            .into_any_element()
    }
}

fn log_text(output: String, failure: bool) -> StyledText {
    let mut offset = 0;
    let highlights = output
        .split_inclusive('\n')
        .filter_map(|line| {
            let range = offset..offset + line.len();
            offset = range.end;
            let color = if failure {
                0xff7070
            } else {
                match log_line_tone(line) {
                    LogTone::Error => 0xff7070,
                    LogTone::Warning => 0xfbbf24,
                    LogTone::Success => 0x4ade80,
                    LogTone::Info => return None,
                }
            };
            Some((
                range,
                HighlightStyle {
                    color: Some(rgb(color).into()),
                    ..Default::default()
                },
            ))
        })
        .collect::<Vec<_>>();
    StyledText::new(output).with_highlights(highlights)
}

#[cfg(test)]
mod tests;
