use super::*;

impl Panel {
    pub(super) fn render_form_card(
        &mut self,
        heading: Control,
        badge: String,
        body: Vec<Control>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let heading = match heading {
            Control::Row {
                label,
                text,
                controls,
            } => self.render_row(label, text, controls, true, cx),
            control => self.control(control, cx),
        };
        let mut card = div()
            .w_full()
            .my(px(6.))
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .bg(p.card)
            .border_1()
            .border_color(p.line)
            .rounded(px(13.))
            .p(px(15.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(heading),
                    )
                    .when(!badge.is_empty(), |d| {
                        d.child(
                            div()
                                .flex_shrink_0()
                                .px(px(8.))
                                .py(px(4.))
                                .rounded_full()
                                .bg(p.card2)
                                .border_1()
                                .border_color(p.line)
                                .text_size(px(11.))
                                .text_color(rgb(p.muted))
                                .child(badge),
                        )
                    }),
            );
        for control in body {
            let content = match control {
                Control::Split {
                    left,
                    right,
                    left_percent,
                } => self.render_split(left, right, left_percent, true, cx),
                control => self.control(control, cx),
            };
            card = card.child(content);
        }
        card.into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_check_row(
        &self,
        id: String,
        label: String,
        detail: String,
        description: String,
        metadata: Vec<ui::Choice>,
        checked: bool,
        enabled: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let active = enabled && self.action_enabled(&id);
        div()
            .id(SharedString::from(format!("native-check-row-{id}")))
            .w_full()
            .min_w_0()
            .my(px(4.))
            .p(px(11.))
            .rounded(px(10.))
            .border_1()
            .border_color(if checked {
                accent.opacity(0.55)
            } else {
                transparent_black()
            })
            .bg(if checked {
                accent.opacity(0.12)
            } else {
                Hsla::from(p.card2)
            })
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(10.))
            .when(active, |d| {
                d.tab_index(0)
                    .cursor_pointer()
                    .hover(|d| d.border_color(accent.opacity(0.55)))
            })
            .when(!active && !checked, |d| d.opacity(0.55))
            .child(
                div()
                    .mt(px(2.))
                    .size(px(15.))
                    .rounded(px(4.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(if checked { accent } else { Hsla::from(p.line) })
                    .when(checked, |d| {
                        d.bg(accent).child(
                            icon(cx, "connection-check")
                                .size(px(11.))
                                .text_color(rgb(0xffffff)),
                        )
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(125.))
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(label),
                    )
                    .when(!detail.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(11.5))
                                .text_color(rgb(p.muted))
                                .child(detail),
                        )
                    })
                    .when(!description.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(11.5))
                                .line_height(relative(1.45))
                                .text_color(rgb(p.muted))
                                .child(description),
                        )
                    }),
            )
            .when(!metadata.is_empty(), |row| {
                row.child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_end()
                        .gap(px(16.))
                        .children(metadata.into_iter().map(|field| {
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(rgb(p.muted))
                                        .child(field.label),
                                )
                                .child(div().text_size(px(12.)).child(field.value))
                        })),
                )
            })
            .on_click(cx.listener(move |s, _, _, cx| {
                if active {
                    s.load(
                        Some(Action {
                            id: id.clone(),
                            value: Some((!checked).to_string()),
                        }),
                        cx,
                    );
                }
            }))
            .into_any_element()
    }
}
