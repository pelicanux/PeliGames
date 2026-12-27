//! Title bar: brand, settings, launcher and window controls. It keeps its size at any scale.
use super::{Assistant, Step, look::Look, window_size};
use crate::widgets::{brand, hint, icons};
use gpui::{prelude::*, *};

const BRAND_FONT: &str = "Jersey 10";

/// A brand name split only by color.
fn wordmark(plain: &'static str, colored: &'static str, look: Look) -> Div {
    div()
        .flex()
        .font_family(BRAND_FONT)
        .font_weight(FontWeight::NORMAL)
        .line_height(relative(1.))
        .text_color(rgb(look.text))
        .child(plain)
        .child(div().text_color(rgb(look.accent)).child(colored))
}

impl Assistant {
    pub(super) fn titlebar(
        &self,
        look: Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let narrow = window.viewport_size().width <= px(420.);
        let close_disabled = (self.busy && self.step != Step::Running) || self.cancelling;
        div()
            .debug_selector(|| "installer-titlebar".into())
            .h(px(window_size::TITLEBAR))
            .flex_shrink_0()
            .pl(px(14.))
            .pr(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(look.line)
            .child(
                div()
                    .id("installer-drag")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
                    .child(brand::logo(24.))
                    .child(wordmark("Pel", "install", look).text_size(px(28.))),
            )
            .child(self.settings_button(look, cx))
            .child(
                look.control(
                    div().id("installer-open-launcher"),
                    self.launcher_opening,
                    0.5,
                )
                .debug_selector(|| "installer-open-launcher".into())
                .h(px(32.))
                .px(px(11.))
                .flex()
                .items_center()
                .rounded(px(10.))
                .border_1()
                .border_color(look.line)
                .bg(look.card)
                .hover(move |button| button.border_color(look.accent(0.6)))
                .tooltip(hint::label(self.text("open_peligames")))
                .child(
                    wordmark("Peli", "Games", look).text_size(if narrow {
                        look.rem(1.25)
                    } else {
                        px(24.)
                    }),
                )
                .when(!self.launcher_opening, |button| {
                    button.on_click(cx.listener(|assistant, _, window, cx| {
                        assistant.open_launcher_from_title(window, cx)
                    }))
                }),
            )
            .child(
                window_control(
                    "installer-minimize",
                    "installer-minimize",
                    self.i18n.section("ui-window-controls", "minimize"),
                    false,
                    look,
                )
                .hover(move |button| button.bg(look.card_strong))
                .on_click(|_, window, _| window.minimize_window()),
            )
            .child(
                window_control(
                    "installer-close",
                    "installer-close",
                    self.text("close"),
                    close_disabled,
                    look,
                )
                .when(!close_disabled, |button| {
                    button
                        .hover(|button| button.bg(rgb(0xef4444)).border_color(rgb(0xef4444)))
                        .on_click(cx.listener(|assistant, _, window, cx| {
                            assistant.request_close(window, cx)
                        }))
                }),
            )
    }
}

fn window_control(
    id: &'static str,
    drawing: &str,
    label: String,
    disabled: bool,
    look: Look,
) -> Stateful<Div> {
    look.control(div().id(id), disabled, 0.45)
        .debug_selector(move || id.into())
        .size(px(32.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(look.line)
        .bg(look.card)
        .tooltip(hint::label(label))
        .child(icons::icon_colored(drawing, rgb(look.muted)).size(px(14.)))
}
