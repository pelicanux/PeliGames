//! The three steps of the guide. Each scene is a small copy of the place where the step happens,
//! drawn with the colors in use, and highlights the one control to press there.
use super::*;

/// The add-on of the examples.
const EXAMPLE: (&str, &str) = ("mango-graphics", "OptiScaler");

/// Height of the scene of a card; the others reach it.
const SCENE: f32 = 125.;

impl Shell {
    pub(super) fn hub_guide_trail(&self, look: Look, fit: Fit, cx: &App) -> Div {
        let scenes = [
            (
                "choose",
                self.guide_card(look, "hub-grid", "explore", "install", cx),
            ),
            (
                "setup",
                self.guide_card(look, "hub-checkcircle", "installed_filter", "configure", cx),
            ),
            ("use", self.guide_game(look, cx)),
        ];
        let last = scenes.len() - 1;
        div()
            .flex()
            .when(fit.stacked, |d| d.flex_col().gap(px(16.)))
            .children(scenes.into_iter().enumerate().map(|(index, (step, scene))| {
                let scene = scene.min_h(look.px(SCENE));
                let text = div()
                    .child(
                        look.text(14., 1.4)
                            .font_weight(FontWeight::BOLD)
                            .child(self.ht(&format!("guide_step_{step}_title"))),
                    )
                    .child(
                        look.text(12., 1.5)
                            .mt(px(3.))
                            .text_color(look.muted)
                            .child(self.ht(&format!("guide_step_{step}"))),
                    );
                let number = number(index + 1, look, cx);
                if fit.stacked {
                    return div()
                        .flex()
                        .items_start()
                        .gap(px(12.))
                        .child(number)
                        .child(scene.w(px(200.)).flex_shrink_0())
                        .child(text.flex_1().min_w_0());
                }
                let rail = div()
                    .h(px(26.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(number)
                    .when(index < last, |d| {
                        d.child(
                            div()
                                .flex_1()
                                .h(px(2.))
                                .rounded(px(2.))
                                .bg(linear_gradient(
                                    90.,
                                    linear_color_stop(look.accent.opacity(0.65), 0.),
                                    linear_color_stop(look.accent.opacity(0.18), 1.),
                                )),
                        )
                        .child(
                            icon(cx, "hub-right")
                                .mr(px(6.))
                                .size(px(12.))
                                .text_color(look.accent.opacity(0.75)),
                        )
                    });
                div()
                    .debug_selector(move || format!("hub-guide-step-{step}"))
                    .flex_1()
                    .min_w_0()
                    .child(rail)
                    .child(
                        div()
                            .mt(px(10.))
                            .when(index < last, |d| d.pr(px(14.)))
                            .child(scene)
                            .child(text.mt(px(11.))),
                    )
            }))
    }

    /// The card of an add-on in one of the tabs of the Hub.
    fn guide_card(&self, look: Look, mark: &str, tab: &str, action: &str, cx: &App) -> Div {
        let item = div()
            .relative()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .size(px(30.))
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .rounded(px(9.))
                    .bg(look.accent.opacity(0.12))
                    .child(icon(cx, EXAMPLE.0).size(px(16.)).text_color(look.accent)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(
                        look.text(12., 1.4)
                            .w_full()
                            .font_weight(FontWeight::BOLD)
                            .truncate()
                            .child(EXAMPLE.1),
                    )
                    .child(
                        look.text(9.5, 1.4)
                            .px(px(5.))
                            .py(px(1.))
                            .rounded(px(5.))
                            .border_1()
                            .border_color(look.accent.opacity(0.16))
                            .bg(look.accent.opacity(0.05))
                            .text_color(look.muted)
                            .child(self.ht("mods")),
                    ),
            );
        let foot = div()
            .relative()
            .pt(px(9.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .border_t_1()
            .border_color(look.line)
            .child(
                div()
                    .w(relative(0.38))
                    .h(px(4.))
                    .rounded(px(3.))
                    .bg(look.line),
            )
            .child(
                highlight(look)
                    .h(px(24.))
                    .flex_shrink_0()
                    .px(px(11.))
                    .rounded_full()
                    .text_size(look.px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.ht(action)),
            );
        scene(look, mark, self.ht(tab), cx).child(item).child(foot)
    }

    /// The add-ons of a game, in its details.
    fn guide_game(&self, look: Look, cx: &App) -> Div {
        let placeholder = |width| {
            div()
                .w(px(width))
                .h(px(22.))
                .rounded(px(7.))
                .border_1()
                .border_color(look.line)
                .bg(look.card)
        };
        let shortcuts = div()
            .relative()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .h(px(22.))
                    .px(px(8.))
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(5.))
                    .rounded(px(7.))
                    .bg(look.accent.opacity(0.22))
                    .text_size(look.px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(icon(cx, "hub-puzzle").size(px(12.)).text_color(look.accent))
                    .child("Add-ons"),
            )
            .child(placeholder(34.))
            .child(placeholder(28.));
        let addon = highlight(look)
            .mt(px(8.))
            .w_full()
            .h(px(36.))
            .px(px(9.))
            .rounded(px(8.))
            .text_size(look.px(11.5))
            .font_weight(FontWeight::BOLD)
            .child(icon(cx, EXAMPLE.0).size(px(14.)).text_color(look.accent))
            .child(div().flex_1().min_w_0().truncate().child(EXAMPLE.1))
            .child(icon(cx, "hub-right").size(px(12.)).text_color(look.muted));
        scene(look, "menu-gamepad", self.ht("guide_game_details"), cx)
            .child(shortcuts)
            .child(addon)
    }
}

fn number(value: usize, look: Look, cx: &App) -> Div {
    let tones = palette(cx).tones;
    div()
        .size(px(26.))
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(rgb(tones.button))
        .shadow(halo(look.accent.opacity(0.14)))
        .text_size(px(12.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(tones.foreground))
        .child(value.to_string())
}

/// The frame of a scene, headed by the name of the place.
fn scene(look: Look, mark: &str, place: String, cx: &App) -> Div {
    let glow = if look.light { 0.08 } else { 0.11 };
    div()
        .relative()
        .p(px(11.))
        .flex()
        .flex_col()
        .gap(px(9.))
        .rounded(px(14.))
        .border_1()
        .border_color(look.line)
        .bg(look.card)
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(13.))
                .bg(linear_gradient(
                    135.,
                    linear_color_stop(look.accent.opacity(glow), 0.),
                    linear_color_stop(look.accent.opacity(0.), 0.62),
                )),
        )
        .child(
            div()
                .relative()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(icon(cx, mark).size(px(14.)).text_color(look.accent))
                .child(
                    look.text(10.5, 1.4)
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(look.muted)
                        .child(place),
                ),
        )
}

/// The one control to press in a scene.
fn highlight(look: Look) -> Div {
    div()
        .relative()
        .flex()
        .items_center()
        .gap(px(5.))
        .border_1()
        .border_color(look.accent.opacity(0.65))
        .bg(look.accent.opacity(0.14))
        .shadow(halo(look.accent.opacity(0.13)))
        .text_color(look.text)
}

fn halo(color: Hsla) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.5),
        spread_radius: px(4.),
    }]
}
