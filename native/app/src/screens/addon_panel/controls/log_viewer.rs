//! Monospace scrollable log viewer reusing PeliGames LogTone classification & clipboard copy.
use super::*;
use crate::screens::library::logs::{LogTone, log_line_tone, strip_ansi};
use gpui::ClipboardItem;

impl Panel {
    pub(super) fn render_log_viewer(
        &mut self,
        text: String,
        copy_label: String,
        more_id: Option<String>,
        more_label: Option<String>,
        empty_text: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let cleaned = strip_ansi(&text);
        let copy_payload = cleaned.clone();

        let mut lines_col = div()
            .id("native-log-lines")
            .w_full()
            .h(px(360.))
            .overflow_y_scroll()
            .p(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(p.line)
            .bg(rgba(0x090b10e0))
            .flex()
            .flex_col()
            .gap(px(2.));

        if cleaned.trim().is_empty() {
            lines_col = lines_col.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .child(empty_text),
            );
        } else {
            for line in cleaned.lines().take(1500) {
                let color = match log_line_tone(line) {
                    LogTone::Error => rgb(0xf87171),
                    LogTone::Warning => rgb(0xfbbf24),
                    LogTone::Success => rgb(0x4ade80),
                    LogTone::Info => rgb(p.text),
                };
                lines_col = lines_col.child(
                    div()
                        .text_size(px(11.5))
                        .line_height(relative(1.4))
                        .text_color(color)
                        .child(line.to_string()),
                );
            }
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
        actions = actions.child(
            button_frame(cx, "native-log-copy")
                .child(copy_label)
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copy_payload.clone()));
                }),
        );
        footer = footer.child(actions);

        div()
            .w_full()
            .min_w_0()
            .py(px(6.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(lines_col)
            .child(footer)
            .into_any_element()
    }
}
