//! ConnectionsPreferences and connected account panels, using typed Rust services.
mod accounts;
pub(crate) mod backend;
pub(crate) mod discord_panel;
mod invitation;
mod options;
use crate::{
    state::Shell,
    widgets::{icons::icon, *},
};
use gpui::{prelude::*, *};
use peligames_desktop::connections::{Action, Service};
fn copy(cx: &App, text: String, size: f32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(size * 1.5))
        .text_color(rgb(palette(cx).muted))
        .child(text)
}
fn card(cx: &App) -> Div {
    div()
        .min_w_0()
        .p(px(18.))
        .border_1()
        .border_color(palette(cx).line)
        .rounded(px(16.))
        .bg(palette(cx).card)
}
fn action(
    cx: &App,
    id: String,
    label: String,
    drawing: &str,
    primary: bool,
    enabled: bool,
) -> Stateful<Div> {
    let colors = palette(cx);
    div()
        .id(SharedString::from(id))
        .focusable()
        .min_h(px(32.))
        .px(px(11.))
        .py(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .rounded(px(8.))
        .border_1()
        .border_color(colors.line)
        .bg(if primary { rgb(colors.text) } else { rgba(0) })
        .text_color(rgb(if primary {
            colors.background
        } else {
            colors.text
        }))
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(13.))
        .when(!enabled, |s| s.opacity(0.45))
        .when(enabled, |s| {
            s.cursor_pointer()
                .hover(|s| s.bg(colors.card2).text_color(rgb(colors.text)))
        })
        .when(!drawing.is_empty(), |d| {
            d.child(icon(cx, drawing).size(px(17.)).text_color(rgb(if primary {
                colors.background
            } else {
                colors.text
            })))
        })
        .child(label)
}
impl Shell {
    pub(super) fn connection_text(&self, section: &str, key: &str) -> String {
        self.i18n.section(section, key)
    }
    pub fn connections_screen(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let scale = self.preferences.scale;
        let width =
            (f32::from(window.bounds().size.width) - self.sidebar_frame.slot - 66.).min(1424.);
        let tab = self.connections.tab;
        let tabs = div()
            .flex()
            .gap(px(3.))
            .p(px(3.))
            .rounded(px(12.))
            .border_1()
            .border_color(palette(cx).line)
            .bg(rgb(palette(cx).surface))
            .children(Service::ALL.map(|service| {
                div()
                    .id(SharedString::from(format!(
                        "connection-tab-{}",
                        service.id()
                    )))
                    .debug_selector(move || format!("connection-tab-{}", service.id()))
                    .track_focus(&self.connections.focus[service.index()])
                    .focusable()
                    .tab_index(if tab == service { 0 } else { -1 })
                    .px(px(12.))
                    .py(px(7.))
                    .rounded(px(9.))
                    .text_size(px(13. * scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .bg(
                        Hsla::from(rgb(palette(cx).accent)).opacity(if tab == service {
                            0.18
                        } else {
                            0.
                        }),
                    )
                    .border_1()
                    .border_color(
                        Hsla::from(rgb(palette(cx).accent)).opacity(if tab == service {
                            0.4
                        } else {
                            0.
                        }),
                    )
                    .cursor_pointer()
                    .child(match service {
                        Service::Discord => "Discord",
                        Service::Matrix => "Matrix",
                    })
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.connections.tab = service;
                        cx.notify();
                    }))
                    .on_key_down(cx.listener(move |s, e: &KeyDownEvent, w, cx| {
                        let i = service.index();
                        let next = match e.keystroke.key.as_str() {
                            "left" | "right" => Some((i + 1) % 2),
                            "home" => Some(0),
                            "end" => Some(1),
                            _ => None,
                        };
                        if let Some(next) = next {
                            s.connections.tab = Service::ALL[next];
                            s.connections.focus[next].focus(w);
                            cx.stop_propagation();
                            cx.notify();
                        }
                    }))
            }));
        let toolbar = div()
            .flex()
            .items_center()
            .justify_between()
            .mb(px(18.))
            .child(tabs)
            .child(
                action(
                    cx,
                    "connections-search".into(),
                    self.i18n.section("ui-settings-modal", "search"),
                    "search",
                    false,
                    true,
                )
                .on_click(cx.listener(|s, _, _, cx| s.pending("Busca das configurações", cx))),
            );
        let single = width <= 850.;
        let left = if single {
            width
        } else {
            (width - 16.) * 1.1 / 2.1
        };
        let right = if single { width } else { (width - 16.) / 2.1 };
        let panels = div()
            .debug_selector(|| "connections-panels".into())
            .flex()
            .flex_wrap()
            .items_start()
            .gap(px(16.))
            .child(self.connection_account(tab, left, scale, cx))
            .child(self.connection_details(tab, right, scale, cx));
        div().id("connections-scroll").flex_1().min_h_0().overflow_y_scroll().px(px(24.)).pt(px(18.)).pb(px(32.)).font_family(crate::widgets::typography::BODY).text_color(rgb(palette(cx).text))
   .child(div().w_full().max_w(px(1440.)).mx_auto().px(px(8.)).pt(px(10.)).pb(px(24.))
    .child(div().mb(px(20.)).child(div().text_size(px(28.*scale)).font_weight(FontWeight::BOLD).child(self.i18n.section("preferences","connections"))).child(div().mt(px(6.)).child(copy(cx,self.i18n.section("preferences","connectionsHint"),15.*scale))))
    .child(div().mt(px(2.)).mb(px(20.)).max_w(px(760.)).child(div().mb(px(6.)).text_size(px(17.*scale)).font_weight(FontWeight::SEMIBOLD).child(self.connection_text("ui-connections-preferences","connect_the_services_you_use"))).child(copy(cx,self.connection_text("ui-connections-preferences","link_an_account_check_access_and_choose_what_to_share"),14.*scale)))
    .child(toolbar).child(panels)
    .when(tab==Service::Discord,|s|s.child(self.discord_presence_card(cx)))
    .child(div().mt(px(20.)).max_w(px(850.)).flex().items_start().gap(px(9.)).child(icon(cx,"installation-info").size(px(14.))).child(copy(cx,self.connection_text("ui-connections-preferences","saved_sessions_use_the_system_keyring_temporary_sessions_stay_in_memory_until_peligames_"),12.*scale))))
   .into_any_element()
    }
}
