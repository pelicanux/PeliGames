//! ThemePreferences and its connected modern/interface CSS. No WebKit frontend.
mod appearance;
pub(crate) mod backend;
mod effects;
mod neon_wave;
mod openrgb;
mod slider;
mod themes;
use crate::{
    navigation::{Route, SettingsPage},
    state::Shell,
    widgets::{
        icons::{icon, icon_colored},
        *,
    },
};
use gpui::{prelude::*, *};
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum InterfaceTab {
    #[default]
    Themes,
    Appearance,
    Effects,
}
fn copy(cx: &App, text: String, size: f32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(size * 1.55))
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
        .bg(if palette(cx).opaque {
            rgb(palette(cx).surface)
        } else {
            palette(cx).card
        })
}
fn badge(_cx: &App, text: String) -> Div {
    div()
        .px(px(7.))
        .py(px(3.))
        .rounded(px(6.))
        .border_1()
        .border_color(rgba(0x84c8ac2e))
        .text_color(rgb(0x84c8ac))
        .text_size(px(12.))
        .child(text)
}
fn radio(cx: &App, selected: bool) -> Div {
    div()
        .size(px(21.))
        .flex_shrink_0()
        .rounded_full()
        .border_1()
        .border_color(if selected {
            Hsla::from(rgb(palette(cx).accent))
        } else {
            Hsla::from(palette(cx).line)
        })
        .when(selected, |s| {
            s.bg(rgb(palette(cx).accent))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    icon_colored("interface-check", rgb(palette(cx).tones.foreground)).size(px(13.)),
                )
        })
}
impl Shell {
    fn interface_text(&self, key: &str) -> String {
        self.i18n.section("ui-preference-pages", key)
    }
    fn pref_text(&self, key: &str) -> String {
        self.i18n.section("preferences", key)
    }
    fn section_heading(
        &self,
        cx: &App,
        drawing: &str,
        title: String,
        description: String,
        scale: f32,
    ) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .mb(px(20.))
            .child(
                div()
                    .size(px(36.))
                    .flex_shrink_0()
                    .rounded(px(10.))
                    .bg(palette(cx).line)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(cx, drawing).size(px(17.))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(15. * scale))
                            .line_height(px(21. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .mb(px(4.))
                            .child(title),
                    )
                    .child(copy(cx, description, 13. * scale)),
            )
    }
    fn exclusive_notice(&self, themes: bool, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .mb(px(16.))
            .text_size(px(13. * self.preferences.scale))
            .text_color(rgb(palette(cx).tones.soft))
            .child(self.pref_text(if themes {
                "exclusiveThemesBeforeLink"
            } else {
                "exclusiveEffectsBeforeLink"
            }))
            .child(
                div()
                    .id(if themes {
                        "themes-connections"
                    } else {
                        "effects-connections"
                    })
                    .underline()
                    .cursor_pointer()
                    .child(self.pref_text("connections"))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.settings_page = SettingsPage::Connections;
                        s.connections.tab = peligames_desktop::connections::Service::Discord;
                        s.navigate(Route::Settings, cx);
                    })),
            )
            .child(self.pref_text("exclusiveEffectsAfterLink"))
    }
    pub fn interface_screen(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let scale = self.preferences.scale;
        let width =
            (f32::from(window.bounds().size.width) - self.sidebar_frame.slot - 66.).min(1424.);
        let tabs = [
            (InterfaceTab::Themes, "themes"),
            (InterfaceTab::Appearance, "appearance"),
            (InterfaceTab::Effects, "effects"),
        ];
        let toolbar = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.))
            .mb(px(18.))
            .child(
                div()
                    .flex()
                    .gap(px(3.))
                    .p(px(3.))
                    .border_1()
                    .border_color(rgba(0xffffff17))
                    .rounded(px(12.))
                    .bg(rgb(palette(cx).surface))
                    .children(tabs.map(|(tab, key)| {
                        div()
                            .id(SharedString::from(format!("interface-tab-{key}")))
                            .debug_selector(move || format!("interface-tab-{key}"))
                            .track_focus(&self.interface_focus[tab as usize])
                            .focusable()
                            .tab_index(if tab == self.interface_tab { 0 } else { -1 })
                            .px(px(12.))
                            .py(px(7.))
                            .rounded(px(9.))
                            .border_1()
                            .border_color(if tab == self.interface_tab {
                                Hsla::from(rgb(palette(cx).accent)).opacity(0.4)
                            } else {
                                transparent_black()
                            })
                            .bg(if tab == self.interface_tab {
                                Hsla::from(rgb(palette(cx).accent)).opacity(0.18)
                            } else {
                                transparent_black()
                            })
                            .text_size(px(13. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if tab == self.interface_tab {
                                0xf2f6ff
                            } else {
                                0xa9b1c1
                            }))
                            .cursor_pointer()
                            .hover(|s| s.bg(Hsla::from(rgb(palette(cx).accent)).opacity(0.07)))
                            .child(self.interface_text(key))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.interface_tab = tab;
                                cx.notify();
                            }))
                            .on_key_down(cx.listener(move |s, event: &KeyDownEvent, window, cx| {
                                let next = match event.keystroke.key.as_str() {
                                    "left" => Some(match tab {
                                        InterfaceTab::Themes => InterfaceTab::Effects,
                                        InterfaceTab::Appearance => InterfaceTab::Themes,
                                        InterfaceTab::Effects => InterfaceTab::Appearance,
                                    }),
                                    "right" => Some(match tab {
                                        InterfaceTab::Themes => InterfaceTab::Appearance,
                                        InterfaceTab::Appearance => InterfaceTab::Effects,
                                        InterfaceTab::Effects => InterfaceTab::Themes,
                                    }),
                                    "enter" | "space" => Some(tab),
                                    "home" => Some(InterfaceTab::Themes),
                                    "end" => Some(InterfaceTab::Effects),
                                    _ => None,
                                };
                                if let Some(next) = next {
                                    s.interface_tab = next;
                                    s.interface_focus[next as usize].focus(window);
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            }))
                    })),
            )
            .child(
                div()
                    .id("interface-search")
                    .h(px(36.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(palette(cx).line)
                    .bg(palette(cx).card)
                    .cursor_pointer()
                    .child(
                        icon(cx, "search")
                            .size(px(17.))
                            .text_color(rgb(palette(cx).muted)),
                    )
                    .when(width > 1120., |s| {
                        s.w(px(132.)).child(copy(
                            cx,
                            self.i18n.section("ui-settings-modal", "search"),
                            12. * scale,
                        ))
                    })
                    .on_click(cx.listener(|s, _, _, cx| s.pending("Busca das configurações", cx))),
            );
        let content = match self.interface_tab {
            InterfaceTab::Themes => self.interface_themes(width, scale, cx),
            InterfaceTab::Appearance => self.interface_appearance(width, scale, cx),
            InterfaceTab::Effects => self.interface_effects(width, scale, cx),
        };
        div().id("interface-scroll").flex_1().min_h_0().overflow_y_scroll().px(px(24.)).pt(px(18.)).pb(px(32.)).font_family(crate::widgets::typography::BODY).text_color(rgb(palette(cx).text))
   .child(div().w_full().max_w(px(1440.)).mx_auto().px(px(8.)).pt(px(10.)).pb(px(24.))
    .child(div().mb(px(20.)).child(div().text_size(px(28.*scale)).font_weight(FontWeight::BOLD).child(self.pref_text("interface"))).child(div().mt(px(6.)).child(copy(cx, self.pref_text("interfaceHint"),15.*scale))))
    .child(div().mt(px(2.)).mb(px(20.)).max_w(px(760.)).child(div().text_size(px(17.*scale)).line_height(px(23.8*scale)).font_weight(FontWeight::SEMIBOLD).mb(px(6.)).child(self.interface_text("make_the_launcher_yours"))).child(copy(cx, self.interface_text("choose_a_theme_adjust_the_appearance_and_customize_effects_when_launching_games"),14.*scale)))
    .child(toolbar).child(content)).into_any_element()
    }
}
