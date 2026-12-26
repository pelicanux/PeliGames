//! Expandable file rows for catalogs.
use super::*;

impl Panel {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_file_row(
        &mut self,
        id: String,
        selected: bool,
        title: String,
        metadata: Vec<ui::Choice>,
        description: String,
        actions: Vec<Control>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let expanded = self.open_disclosures.contains(&id);
        let accent = Hsla::from(rgb(p.accent));
        let heading = div()
            .id(SharedString::from(id.clone()))
            .tab_index(0)
            .min_h(px(50.))
            .px(px(13.))
            .py(px(9.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.))
            .bg(if selected {
                accent.opacity(0.11)
            } else {
                Hsla::from(p.card2)
            })
            .cursor_pointer()
            .hover(|style| style.bg(accent.opacity(0.10)))
            .when(selected, |d| {
                d.child(
                    icon(cx, "connection-check")
                        .size(px(15.))
                        .text_color(accent),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w(px(175.))
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(12.))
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
                    }))
                    .child(
                        div()
                            .size(px(23.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(if expanded {
                                accent
                            } else {
                                accent.opacity(0.13)
                            })
                            .child(
                                icon(cx, "chevronDown")
                                    .size(px(14.))
                                    .text_color(if expanded {
                                        Hsla::from(rgb(0x101218))
                                    } else {
                                        accent
                                    })
                                    .with_transformation(Transformation::rotate(radians(
                                        if expanded { std::f32::consts::PI } else { 0. },
                                    ))),
                            ),
                    ),
            )
            .on_click(cx.listener(move |panel, _, _, cx| {
                if !panel.open_disclosures.remove(&id) {
                    panel.open_disclosures.insert(id.clone());
                }
                cx.notify();
            }));

        let mut row = div()
            .w_full()
            .min_w_0()
            .my(px(3.))
            .rounded(px(9.))
            .overflow_hidden()
            .border_1()
            .border_color(p.line)
            .child(heading);
        if expanded {
            row = row.child(
                div()
                    .px(px(13.))
                    .py(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .bg(p.card)
                    .border_t_1()
                    .border_color(p.line)
                    .when(!description.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(13.))
                                .line_height(relative(1.45))
                                .child(description),
                        )
                    })
                    .child(self.render_inline(actions, cx)),
            );
        }
        row.into_any_element()
    }
}
