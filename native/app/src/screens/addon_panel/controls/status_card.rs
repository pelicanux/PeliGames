use super::*;

impl Panel {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_status_card(
        &mut self,
        icon_name: String,
        tone: ui::StatusTone,
        title: String,
        subtitle: String,
        body: Vec<Control>,
        actions: Vec<Control>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let color = Hsla::from(rgb(match tone {
            ui::StatusTone::Accent => p.accent,
            ui::StatusTone::Success => {
                if p.light {
                    0x047857
                } else {
                    0x24c894
                }
            }
            ui::StatusTone::Danger => {
                if p.light {
                    0xb91c1c
                } else {
                    0xef8585
                }
            }
            ui::StatusTone::Muted => p.muted,
        }));
        let mut copy = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.))
            .when(!title.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
            })
            .when(!subtitle.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(p.muted))
                        .child(subtitle),
                )
            });
        for control in body {
            copy = copy.child(match control {
                // The state has the color of the card.
                Control::StatusStrip { badge, detail, success, actions } => {
                    self.render_status_strip(badge, detail, success, Some(color), actions, cx)
                }
                control => self.control(control, cx),
            });
        }
        if !actions.is_empty() {
            copy = copy.child(div().pt(px(4.)).child(self.render_inline(actions, cx)));
        }
        div()
            .w_full()
            .min_w_0()
            .my(px(4.))
            .p(px(14.))
            .rounded(px(15.))
            .border_1()
            .border_color(p.line)
            .bg(p.card)
            .flex()
            .items_start()
            .gap(px(12.))
            .child(
                div()
                    .size(px(36.))
                    .flex_shrink_0()
                    .rounded(px(11.))
                    .bg(color.opacity(0.12))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::widgets::icons::icon_colored(&icon_name, color)),
            )
            .child(copy)
            .into_any_element()
    }
}
