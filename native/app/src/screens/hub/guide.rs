use super::*;
impl Shell {
    pub(super) fn hub_guide(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let mut visual = div().flex().flex_wrap().gap(px(20.)).mt(px(30.));
        for (index, key, mark) in [
            (0, "guide_choose", "addonStore"),
            (1, "guide_install", "hub-checkcircle"),
            (2, "guide_use", "library"),
        ] {
            let mut excerpt = div()
                .min_h(px(160.))
                .p(px(15.))
                .rounded(px(14.))
                .border_1()
                .border_color(p.line)
                .bg(p.card)
                .flex()
                .flex_col()
                .gap(px(15.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(icon(cx, mark).text_color(rgb(p.accent)))
                        .child(self.ht(match index {
                            0 => "store",
                            1 => "installed_filter",
                            _ => "guide_game_details",
                        })),
                );
            if index < 2 {
                excerpt = excerpt.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .size(px(36.))
                                .rounded(px(9.))
                                .bg(Hsla::from(rgb(p.accent)).opacity(0.12))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon(cx, "mango-graphics")),
                        )
                        .child(
                            div()
                                .flex_1()
                                .child(div().font_weight(FontWeight::BOLD).child("OptiScaler"))
                                .child(
                                    div().text_size(px(11.)).text_color(rgb(p.muted)).child(
                                        self.ht(if index == 0 { "mods" } else { "enabled" }),
                                    ),
                                ),
                        ),
                );
                excerpt = excerpt.child(
                    div()
                        .flex()
                        .justify_between()
                        .child(self.ht(if index == 0 { "install" } else { "configure" }))
                        .child(
                            icon(
                                cx,
                                if index == 0 {
                                    "hub-download"
                                } else {
                                    "hub-settings"
                                },
                            )
                            .text_color(rgb(p.accent)),
                        ),
                );
            } else {
                excerpt = excerpt
                    .child(
                        div().flex().gap(px(6.)).text_size(px(10.)).children(
                            ["mods", "frame-generation", "captures"]
                                .into_iter()
                                .map(|k| {
                                    div()
                                        .pb(px(8.))
                                        .border_b_2()
                                        .border_color(rgb(p.accent))
                                        .child(self.ht(k))
                                }),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(icon(cx, "mango-graphics"))
                            .child("OptiScaler")
                            .child(icon(cx, "chevronDown")),
                    );
            }
            visual = visual.child(
                div()
                    .flex_1()
                    .min_w(px(220.))
                    .text_size(px(12.8))
                    .child(excerpt)
                    .child(
                        div()
                            .mt(px(12.))
                            .line_height(relative(1.7))
                            .text_color(rgb(p.muted))
                            .child(self.ht(key)),
                    ),
            );
        }
        div()
            .max_w(px(980.))
            .mx_auto()
            .w_full()
            .pt(px(20.))
            .px(px(6.))
            .pb(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .text_color(rgb(p.accent))
                    .child(icon(cx, "hub-puzzle"))
                    .child(self.ht("guide_eyebrow")),
            )
            .child(
                div()
                    .my(px(14.))
                    .text_size(px(32.))
                    .font_weight(FontWeight::BOLD)
                    .child(self.ht("guide_title")),
            )
            .child(
                div()
                    .max_w(px(700.))
                    .text_size(px(14.4))
                    .line_height(relative(1.7))
                    .text_color(rgb(p.muted))
                    .child(self.ht("guide_description")),
            )
            .child(visual)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(24.))
                    .my(px(24.))
                    .text_size(px(12.8))
                    .line_height(relative(1.7))
                    .text_color(rgb(p.muted))
                    .children(
                        ["guide_tabs", "guide_optional"]
                            .into_iter()
                            .map(|k| div().flex_1().min_w(px(240.)).child(self.ht(k))),
                    ),
            )
            .child(
                div()
                    .py(px(16.))
                    .border_t_1()
                    .border_color(p.line)
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .text_size(px(12.))
                    .line_height(relative(1.7))
                    .text_color(rgb(p.muted))
                    .child(icon(cx, "hub-info").size(px(14.)))
                    .child(self.ht("guide_components")),
            )
            .children(
                self.hub
                    .error
                    .clone()
                    .map(|e| div().text_color(rgb(0xff9999)).child(e)),
            )
            .child(
                div()
                    .mt(px(24.))
                    .flex()
                    .justify_end()
                    .gap(px(10.))
                    .child(
                        self.hub_control(
                            "hub-guide-skip".into(),
                            self.ht("guide_later"),
                            Action::Complete(false),
                            cx,
                        )
                        .h(px(42.)),
                    )
                    .child(
                        self.hub_control(
                            "hub-guide-open".into(),
                            self.ht("guide_open"),
                            Action::Complete(true),
                            cx,
                        )
                        .h(px(42.))
                        .bg(rgb(0xf2f3f8))
                        .text_color(rgb(0x141724))
                        .child(icon(cx, "addonStore").text_color(rgb(0x141724))),
                    ),
            )
            .into_any_element()
    }
}
