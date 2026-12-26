//! Compact component status rows from softwareStatus.css.
use super::*;
impl Panel {
    pub(super) fn inventory(
        &self,
        label: String,
        hint: String,
        items: Vec<ui::StatusItem>,
        cx: &App,
    ) -> AnyElement {
        let p = palette(cx);
        let width = f32::from(self.bounds.get().size.width);
        let sidebar = if self.target == peligames_addon_kit::manifest::Target::Settings {
            0.
        } else if width <= 640. {
            (width * 0.29).max(105.)
        } else {
            (width * 0.24).clamp(170., 220.)
        };
        let available = (width - sidebar - 28.).max(1.);
        let columns = ((available + 22.) / 252.).floor().clamp(1., 3.) as usize;
        let extent =
            ((available - 22. * columns.saturating_sub(1) as f32) / columns as f32).max(1.);
        let mut rows = div().flex().flex_wrap().gap_x(px(22.)).gap_y(px(8.));
        for item in items {
            rows = rows.child(
                div()
                    .w(px(extent))
                    .min_w_0()
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .text_size(px(12.))
                            .child(div().size(px(7.)).rounded_full().bg(if item.present {
                                Hsla::from(rgb(0x39b978))
                            } else {
                                Hsla::from(rgb(p.muted)).opacity(0.5)
                            }))
                            .child(item.label),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(11.))
                            .text_color(rgb(p.muted))
                            .child(item.value),
                    ),
            );
        }
        div()
            .pt(px(12.))
            .border_t_1()
            .border_color(p.line)
            .child(
                div()
                    .mb(px(10.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(label),
            )
            .child(rows)
            .child(
                div()
                    .mt(px(10.))
                    .text_size(px(11.))
                    .line_height(relative(1.5))
                    .text_color(rgb(p.muted))
                    .child(hint),
            )
            .into_any_element()
    }
}
