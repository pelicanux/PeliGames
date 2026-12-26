//! Monospace scrollable log viewer reusing PeliGames LogTone classification & clipboard copy.
use super::*;
use crate::screens::library::logs::{LogTone, log_line_tone, strip_ansi};
use gpui::ClipboardItem;
use std::ops::Range;

const SCROLL: &str = "log-viewer";
/// How close to the end still counts as following the log.
const FOLLOW_DISTANCE: f32 = 32.;

/// Lines on screen, kept so that a refresh only touches what changed.
pub(in crate::screens::addon_panel) struct LogLines {
    source: String,
    text: String,
    lines: Rc<Vec<(LogTone, SharedString)>>,
}

/// What a refreshed log did to the lines already shown.
#[derive(Debug, PartialEq)]
enum Change {
    /// Lines left at the start and lines added at the end.
    Moved { dropped: usize, added: usize },
    /// Earlier lines came in at the start, maybe with new ones at the end.
    Extended { before: usize, added: usize },
    Replaced,
}

fn compare<T: PartialEq>(old: &[T], new: &[T]) -> Change {
    if old.is_empty() || new.is_empty() {
        return Change::Replaced;
    }
    if let Some(dropped) = (0..old.len())
        .find(|&dropped| old.len() - dropped <= new.len() && old[dropped..] == new[..old.len() - dropped])
    {
        return Change::Moved { dropped, added: new.len() - (old.len() - dropped) };
    }
    match (1..=new.len().saturating_sub(old.len())).find(|&before| new[before..before + old.len()] == *old) {
        Some(before) => Change::Extended { before, added: new.len() - before - old.len() },
        None => Change::Replaced,
    }
}

impl Panel {
    /// The virtual list of the log, following its end unless the reader moved away.
    fn log_list(&mut self, source: &str) -> ListState {
        let state = self.scrolls.entry(SCROLL.into()).or_insert_with(|| {
            crate::widgets::scrollbar::ScrollbarState::for_list(
                ListState::new(0, ListAlignment::Top, px(200.)).measure_all(),
            )
        });
        let list = state.list().expect("the log uses a virtual list").clone();
        if self.log.as_ref().is_some_and(|log| log.source == source) {
            return list;
        }
        let text = strip_ansi(source);
        let lines: Vec<_> = if text.trim().is_empty() {
            Vec::new()
        } else {
            text.lines().map(|line| (log_line_tone(line), SharedString::from(line.to_owned()))).collect()
        };
        let distance = f32::from(list.max_offset_for_scrollbar().height + list.scroll_px_offset_for_scrollbar().y);
        let mut follow = distance < FOLLOW_DISTANCE;
        let splice = |range: Range<usize>, count| list.splice(range, count);
        let old = self.log.as_ref().map_or(&[][..], |log| &log.lines[..]);
        match compare(old, &lines) {
            Change::Moved { dropped, added } => {
                // Back to only the latest lines, and the ones being read are gone.
                follow |= lines.len() < old.len() && list.logical_scroll_top().item_ix < dropped;
                splice(old.len()..old.len(), added);
                splice(0..dropped, 0);
            }
            Change::Extended { before, .. } => {
                let mut top = list.logical_scroll_top();
                top.item_ix += before;
                list.reset(lines.len());
                list.scroll_to(top);
            }
            Change::Replaced => {
                follow = true;
                list.reset(lines.len());
            }
        }
        if follow {
            list.scroll_to(ListOffset { item_ix: lines.len(), offset_in_item: px(0.) });
        }
        self.log = Some(LogLines { source: source.to_owned(), text, lines: Rc::new(lines) });
        list
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_log_viewer(
        &mut self,
        text: String,
        copy_label: String,
        more_id: Option<String>,
        more_label: Option<String>,
        empty_text: String,
        extra: Vec<Control>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let list_state = self.log_list(&text);
        let lines = self.log.as_ref().map(|log| log.lines.clone()).unwrap_or_default();

        let mut output = div()
            .id("native-log-lines")
            .debug_selector(|| "native-log-lines".into())
            .relative()
            .w_full()
            .h(px(360.))
            .p(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(p.line)
            .bg(rgba(0x090b10e0));
        if lines.is_empty() {
            output = output.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .child(empty_text),
            );
        } else {
            let info = rgb(p.text);
            output = output.child(
                list(list_state, move |index, _, _| {
                    // The list may still hold the previous count for one frame.
                    let Some((tone, line)) = lines.get(index) else {
                        return div().into_any_element();
                    };
                    let color = match tone {
                        LogTone::Error => rgb(0xf87171),
                        LogTone::Warning => rgb(0xfbbf24),
                        LogTone::Success => rgb(0x4ade80),
                        LogTone::Info => info,
                    };
                    div()
                        .w_full()
                        .pb(px(2.))
                        .text_size(px(11.5))
                        .line_height(relative(1.4))
                        .text_color(color)
                        .child(line.clone())
                        .into_any_element()
                })
                .with_nested_scroll()
                .size_full(),
            );
            let state = self.scrolls[SCROLL].clone();
            output = output.children(crate::widgets::scrollbar::vertical_scrollbar(
                "native-scrollbar-log",
                &state,
                2.,
                |s: &mut Self, hover, _| {
                    if let Some(entry) = s.scrolls.get_mut(SCROLL) {
                        entry.hover = hover;
                    }
                },
                |s: &mut Self, y, _| {
                    if let Some(entry) = s.scrolls.get_mut(SCROLL) {
                        entry.start_thumb_drag(y);
                    }
                },
                self.reduce_motion,
                cx,
            ));
        }

        let legend = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.))
            .text_size(px(11.5))
            .child(div().text_color(rgb(0xf87171)).child(self.label("Erro", "Error")))
            .child(div().text_color(rgb(0xfbbf24)).child(self.label("Alerta", "Warning")))
            .child(div().text_color(rgb(0x4ade80)).child(self.label("Sucesso", "Success")))
            .child(div().text_color(rgb(p.text)).child(self.label("Informação", "Info")));

        let mut footer = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(legend);

        let mut actions = div().flex().items_center().gap(px(8.));
        if let (Some(mid), Some(mlabel)) = (more_id, more_label) {
            let active = self.action_enabled(&mid);
            actions = actions.child(
                button_frame(cx, SharedString::from(format!("native-log-more-{mid}")))
                    .when(!active, |d| d.opacity(0.45))
                    .child(mlabel)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if active {
                            s.load(
                                Some(Action {
                                    id: mid.clone(),
                                    value: None,
                                }),
                                cx,
                            );
                        }
                    })),
            );
        }
        for control in extra {
            actions = actions.child(self.control(control, cx));
        }
        actions = actions.child(
            button_frame(cx, "native-log-copy")
                .child(copy_label)
                .on_click(cx.listener(|s, _, _, cx| {
                    if let Some(log) = &s.log {
                        cx.write_to_clipboard(ClipboardItem::new_string(log.text.clone()));
                    }
                })),
        );
        footer = footer.child(actions);

        div()
            .w_full()
            .min_w_0()
            .py(px(6.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(output)
            .child(footer)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Change, compare};

    #[test]
    fn a_refreshed_log_keeps_the_lines_already_shown() {
        let lines = |range: std::ops::Range<u32>| range.collect::<Vec<_>>();
        for (old, new, expected) in [
            (0..5, 0..5, Change::Moved { dropped: 0, added: 0 }),
            (0..5, 0..8, Change::Moved { dropped: 0, added: 3 }),
            (0..5, 2..7, Change::Moved { dropped: 2, added: 2 }),
            // Back to the latest lines, then more of the earlier ones.
            (0..9, 6..10, Change::Moved { dropped: 6, added: 1 }),
            (5..9, 0..9, Change::Extended { before: 5, added: 0 }),
            (5..9, 0..11, Change::Extended { before: 5, added: 2 }),
            (0..5, 20..30, Change::Replaced),
            (0..0, 0..3, Change::Replaced),
        ] {
            assert_eq!(compare(&lines(old.clone()), &lines(new.clone())), expected, "{old:?} -> {new:?}");
        }
    }
}
