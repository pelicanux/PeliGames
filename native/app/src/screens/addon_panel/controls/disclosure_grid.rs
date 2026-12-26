//! A locally expandable grid of cards with per-card actions.
use super::*;

impl Panel {
    pub(super) fn render_disclosure_grid(
        &self,
        id: String,
        label: String,
        cards: Vec<ui::DisclosureCard>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let expanded = self.open_disclosures.contains(&id);
        let width = f32::from(self.bounds.get().size.width);
        let page_padding = if width <= 640. { 32. } else { 56. };
        let available = (width - page_padding - 34.).max(0.);
        let columns = ((available + 10.) / 240.).floor().max(1.) as usize;
        let columns = columns.min(cards.len().max(1)) as u16;
        let toggle_id = id.clone();
        div()
            .id(SharedString::from(id))
            .w_full()
            .min_w_0()
            .px(px(16.))
            .py(px(12.))
            .rounded(px(13.))
            .border_1()
            .border_color(p.line)
            .bg(p.card)
            .flex()
            .flex_col()
            .items_start()
            .gap(px(10.))
            .child(
                div()
                    .id("disclosure-toggle")
                    .tab_index(0)
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .py(px(3.))
                    .text_size(px(13.5))
                    .text_color(rgb(p.text))
                    .cursor_pointer()
                    .hover(|style| style.text_color(rgb(p.accent)))
                    .child(icon(cx, "chevronDown").size(px(13.)).with_transformation(
                        Transformation::rotate(radians(if expanded {
                            0.
                        } else {
                            -std::f32::consts::FRAC_PI_2
                        })),
                    ))
                    .child(div().underline().child(label))
                    .on_click(cx.listener(move |panel, _, _, cx| {
                        if !panel.open_disclosures.remove(&toggle_id) {
                            panel.open_disclosures.insert(toggle_id.clone());
                        }
                        cx.notify();
                    })),
            )
            .when(expanded, |panel| {
                panel.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .grid()
                        .grid_cols(columns)
                        .gap(px(10.))
                        .children(cards.into_iter().map(|card| self.disclosure_card(card, cx))),
                )
            })
            .into_any_element()
    }

    fn disclosure_card(&self, card: ui::DisclosureCard, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        let active = card.action_enabled && self.action_enabled(&card.action_id);
        let id = card.action_id;
        div()
            .relative()
            .min_w_0()
            .rounded(px(10.))
            .border_1()
            .border_color(p.line)
            .bg(p.card2)
            .p(px(11.))
            .pr(px(70.))
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(card.title),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .child(card.metadata),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .child(card.detail),
            )
            .when(!card.description.is_empty(), |d| {
                d.child(div().mt(px(6.)).text_size(px(13.5)).child(card.description))
            })
            .child(
                button_frame(cx, SharedString::from(format!("native-action-{id}")))
                    .absolute()
                    .top(px(11.))
                    .right(px(11.))
                    .w(px(52.))
                    .h(px(37.))
                    .px_0()
                    .rounded(px(10.))
                    .bg(rgb(p.accent))
                    .border_0()
                    .when(!active, |d| d.opacity(0.45))
                    .when(active, |d| {
                        d.tab_index(0).hover(|style| style.opacity(0.88))
                    })
                    .child(
                        icon(cx, &card.action_icon)
                            .size(px(17.))
                            .text_color(rgb(0x101218)),
                    )
                    .tooltip(move |_, cx| {
                        cx.new(|_| crate::screens::hub::Tip(card.action_label.clone()))
                            .into()
                    })
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if active {
                            s.trigger_action(id.clone(), cx);
                        }
                    })),
            )
            .into_any_element()
    }
}
