//! The accounts of the person, what they unlock and what they show to the others.
mod accounts;
pub(crate) mod backend;
mod benefits;
pub(crate) mod discord_panel;
mod invitation;
mod menu;
mod options;
#[cfg(all(test, feature = "ui-tests"))]
mod tests;

use crate::{
    screens::social::Look,
    state::Shell,
    widgets::{
        icons::{icon, icon_colored},
        *,
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::connections::{Action, Service};

const GAP: f32 = 16.;
/// Below this width the cards are one under the other.
const TWO_COLUMNS: f32 = 720.;

fn name(service: Service) -> &'static str {
    match service {
        Service::Discord => "Discord",
        Service::Matrix => "Matrix",
    }
}

fn drawing(service: Service) -> &'static str {
    match service {
        Service::Discord => "connection-discord",
        Service::Matrix => "connection-matrix",
    }
}

fn card(look: Look, cx: &App) -> Div {
    div()
        .relative()
        .min_w_0()
        .p(look.px(18.))
        .rounded(look.px(16.))
        .border_1()
        .border_color(palette(cx).line)
        .bg(palette(cx).card)
        .backdrop_blur(px(palette(cx).page_blur))
}

fn title(look: Look, text: String) -> Div {
    div()
        .text_size(look.px(16.))
        .line_height(look.px(22.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

fn note(look: Look, text: String) -> Div {
    look.note(text).text_size(look.px(13.)).line_height(look.px(19.))
}

/// A button that the keyboard also reaches.
fn button(
    look: Look,
    id: String,
    drawing: &str,
    label: String,
    primary: bool,
    enabled: bool,
) -> Stateful<Div> {
    look.button(id, drawing, label, primary)
        .h(look.px(36.))
        .text_size(look.px(13.5))
        .map(|d| if enabled { reached(look, d) } else { d.opacity(0.45).cursor_default() })
}

fn reached(look: Look, control: Stateful<Div>) -> Stateful<Div> {
    control.focusable().tab_index(0).focus(move |d| d.border_color(look.accent))
}

impl Shell {
    fn connection_text(&self, key: &str) -> String {
        self.i18n.section("connections", key)
    }

    pub fn connections_screen(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let look = Look::of(self.preferences.scale, cx);
        let room = f32::from(window.bounds().size.width) - self.sidebar_frame.slot - 66.;
        let columns = room >= TWO_COLUMNS * look.scale;
        let pair = |id: &'static str, first: Div, second: Div| {
            let side = |card: Div| card.when(columns, |d| d.flex_1().flex_basis(px(0.)));
            div()
                .debug_selector(move || id.into())
                .flex()
                .when(!columns, |d| d.flex_col())
                .gap(px(GAP))
                .child(side(first))
                .child(side(second))
        };
        let accounts = pair(
            "connections-accounts",
            self.connection_account(Service::Discord, look, cx),
            self.connection_account(Service::Matrix, look, cx),
        );
        let choices = pair(
            "connections-choices",
            self.connection_shown_to_others(look, cx),
            self.connection_conversations(look, cx),
        );
        let heading = div()
            .mb(px(4.))
            .child(
                div()
                    .text_size(look.px(28.))
                    .font_weight(FontWeight::BOLD)
                    .child(self.i18n.section("preferences", "connections")),
            )
            .child(
                note(look, self.i18n.section("preferences", "connectionsHint"))
                    .mt(px(6.))
                    .text_size(look.px(15.)),
            );
        div()
            .id("connections-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(32.))
            .pt(px(28.))
            .pb(px(56.))
            .font_family(typography::BODY)
            .text_color(rgb(palette(cx).text))
            .child(
                div()
                    .w_full()
                    .max_w(px(1180.))
                    .mx_auto()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .child(heading)
                    .child(accounts)
                    .child(self.connection_benefits(look, cx))
                    .child(choices),
            )
            .into_any_element()
    }
}
