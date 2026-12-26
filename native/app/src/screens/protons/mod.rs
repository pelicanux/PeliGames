//! ProtonPreferences + ProtonDistributionCards and their connected CSS.
mod backend;
mod cards;
mod confirmation;
use crate::{
    state::Shell,
    widgets::{icons::icon, *},
};
use gpui::{prelude::*, *};
use peligames_desktop::proton::{Family, Operations, Progress, RunnerRelease};

pub struct Distribution {
    pub family: Family,
    pub author: &'static str,
    pub artwork: &'static str,
    pub note: Option<&'static str>,
}
fn proton_display_name(family: Family) -> &'static str {
    if family == Family::CachyosWineland {
        return "Proton Wineland";
    }
    let name = family.latest_name();
    name.strip_suffix(" Latest").unwrap_or(name)
}

pub const DISTRIBUTIONS: [Distribution; 5] = [
    Distribution {
        family: Family::GeProton,
        author: "GloriousEggroll",
        artwork: "ge-proton.png",
        note: None,
    },
    Distribution {
        family: Family::CachyosProton,
        author: "CachyOS",
        artwork: "cachyos.svg",
        note: None,
    },
    Distribution {
        family: Family::CachyosWineland,
        author: "nanomatters",
        artwork: "proton.svg",
        note: Some("runtime_note_2"),
    },
    Distribution {
        family: Family::WineStaging,
        author: "Kron4ek",
        artwork: "wine.svg",
        note: Some("runtime_note_1"),
    },
    Distribution {
        family: Family::WineProton,
        author: "Kron4ek",
        artwork: "wine.svg",
        note: Some("runtime_note_1"),
    },
];
#[derive(Default)]
pub struct CardState {
    pub release: Option<RunnerRelease>,
    pub checking: bool,
    pub message: Option<String>,
}
#[derive(Clone)]
pub enum Confirmation {
    Steam,
    Remove { family: Family, version: String },
}
pub struct State {
    pub loaded: bool,
    pub material: crate::widgets::dialog::Material,
    pub cards: [CardState; 5],
    pub active: Option<Family>,
    pub progress: Option<Progress>,
    pub progress_family: Option<Family>,
    pub cancelling: bool,
    pub removing: bool,
    pub operations: Operations,
    pub confirmation: Option<Confirmation>,
    pub focus: [FocusHandle; 2],
    pub steam_focus: FocusHandle,
}
impl State {
    pub fn new(cx: &mut App) -> Self {
        Self {
            loaded: false,
            material: Default::default(),
            cards: std::array::from_fn(|_| CardState::default()),
            active: None,
            progress: None,
            progress_family: None,
            cancelling: false,
            removing: false,
            operations: Operations::default(),
            confirmation: None,
            focus: std::array::from_fn(|_| cx.focus_handle()),
            steam_focus: cx.focus_handle(),
        }
    }
    pub fn busy(&self) -> bool {
        self.active.is_some() || self.removing
    }
}
impl Drop for State {
    fn drop(&mut self) {
        self.operations.cancel();
    }
}
pub fn index(f: Family) -> usize {
    DISTRIBUTIONS
        .iter()
        .position(|d| d.family == f)
        .expect("known runner family")
}
fn copy(cx: &App, text: String, size: f32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(size * 1.55))
        .text_color(rgb(palette(cx).muted))
        .child(text)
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
    let primary_fill = Hsla::from(rgb(colors.text));
    let foreground = rgb(if primary {
        colors.background
    } else {
        colors.text
    });

    div()
        .id(SharedString::from(id))
        .min_h(px(30.))
        .px(px(10.))
        .py(px(4.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .rounded(px(8.))
        .border_1()
        .border_color(if primary {
            transparent_black()
        } else {
            colors.line.into()
        })
        .bg(if primary {
            primary_fill
        } else {
            transparent_black()
        })
        .text_color(foreground)
        .text_size(px(13.))
        .font_weight(if primary {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .when(!enabled, |s| s.opacity(0.45))
        .when(enabled, |s| {
            s.cursor_pointer().hover(|s| {
                s.bg(if primary {
                    primary_fill.opacity(0.88)
                } else {
                    colors.card2.into()
                })
            })
        })
        .child(icon(cx, drawing).size(px(15.)).text_color(foreground))
        .child(label)
}
impl Shell {
    fn proton_text(&self, key: &str) -> String {
        self.i18n.section("ui-proton-distribution-cards", key)
    }
    pub fn protons_screen(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let scale = self.preferences.scale;
        let width =
            (f32::from(window.bounds().size.width) - self.sidebar_frame.slot - 66.).min(1424.);
        let columns = if width <= 780. { 1 } else { 2 };
        let header = div()
            .mb(px(14.))
            .child(
                div()
                    .text_size(px(28. * scale))
                    .font_weight(FontWeight::BOLD)
                    .child(self.i18n.section("preferences", "protons")),
            )
            .child(div().mt(px(6.)).child(copy(
                cx,
                self.i18n.section("preferences", "protonsHint"),
                15. * scale,
            )));
        let intro = div()
            .mb(px(12.))
            .max_w(px(760.))
            .child(
                div()
                    .text_size(px(17. * scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .mb(px(6.))
                    .child(self.i18n.section("preferences", "distribution")),
            )
            .child(copy(
                cx,
                self.i18n.section(
                    "ui-preference-pages",
                    "install_your_preferred_version_then_select_it_in_each_game_s_options",
                ),
                14. * scale,
            ));
        let grid = div()
            .grid()
            .grid_cols(columns)
            .flex_shrink_0()
            .gap(px(12.))
            .children(DISTRIBUTIONS.iter().map(|d| self.proton_card(d, scale, cx)));
        let steam_switch = div()
            .id("protons-steam-scan")
            .debug_selector(|| "protons-steam-scan".into())
            .track_focus(&self.protons.steam_focus)
            .focusable()
            .max_w(px(430.))
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor_pointer()
            .when(self.protons.busy(), |s| s.opacity(0.5))
            .child(
                div()
                    .w(px(40.))
                    .h(px(23.))
                    .rounded_full()
                    .border_1()
                    .border_color(rgba(0xffffff33))
                    .bg(if self.preferences.scan_steam_protons {
                        rgb(palette(cx).accent)
                    } else {
                        rgba(0xffffff1f)
                    })
                    .child(
                        div()
                            .size(px(17.))
                            .m(px(2.))
                            .ml(px(if self.preferences.scan_steam_protons {
                                19.
                            } else {
                                2.
                            }))
                            .rounded_full()
                            .bg(rgb(0xe2e8f0)),
                    ),
            )
            .child(
                div()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(14. * scale))
                            .child(self.i18n.section("preferences", "steamScan")),
                    )
                    .child(copy(
                        cx,
                        self.i18n.section("preferences", "steamHint"),
                        12. * scale,
                    )),
            )
            .on_click(cx.listener(|s, _, _, cx| s.toggle_steam_runners(cx)))
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    s.toggle_steam_runners(cx);
                    cx.stop_propagation();
                }
            }));
        let steam = div()
            .mb(px(16.))
            .py(px(10.))
            .border_t_1()
            .border_b_1()
            .border_color(palette(cx).line)
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(20.))
            .gap_y(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(220.))
                    .child(
                        div()
                            .mb(px(5.))
                            .text_size(px(15. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.i18n.section("preferences", "steam")),
                    )
                    .child(copy(
                        cx,
                        self.i18n.section(
                            "ui-preference-pages",
                            "include_versions_already_installed_by_steam_among_your_game_s_options",
                        ),
                        13. * scale,
                    )),
            )
            .child(steam_switch);
        div()
            .id("protons-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(24.))
            .pt(px(18.))
            .pb(px(32.))
            .font_family(crate::widgets::typography::BODY)
            .text_color(rgb(palette(cx).text))
            .child(
                div()
                    .w_full()
                    .max_w(px(1440.))
                    .mx_auto()
                    .px(px(8.))
                    .pt(px(10.))
                    .pb(px(24.))
                    .child(header)
                    .child(steam)
                    .child(intro)
                    .child(grid),
            )
            .into_any_element()
    }
}
