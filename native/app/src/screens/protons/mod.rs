//! ProtonPreferences + ProtonDistributionCards and their connected CSS.
mod backend;
mod cards;
mod confirmation;
pub(crate) mod family;
use crate::{
    i18n::Translations,
    state::Shell,
    widgets::{icons::icon, transfer::Transfer, *},
};
use gpui::{prelude::*, *};
use peligames_desktop::{
    DesktopServices,
    proton::{Family, Operations, Progress, RunnerRelease},
};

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
    pub message: Option<Message>,
}
#[derive(PartialEq, Eq)]
pub enum Message {
    Installed,
    Uninstalled,
    Cancelled,
    Error(String),
}
impl Message {
    fn text(&self, i18n: &Translations) -> String {
        match self {
            Self::Installed => i18n.section("runners", "installed"),
            Self::Uninstalled => i18n.section("runners", "uninstalled"),
            Self::Cancelled => i18n.section("runners", "cancelled"),
            Self::Error(error) => error.clone(),
        }
    }
}
/// What the owner of a manager does about it.
pub enum Event {
    /// Whether the versions installed by Steam are listed.
    ScanSteam(bool),
    /// A distribution was checked; carries the version that updates the installed one.
    Checked {
        family: Family,
        update: Option<String>,
    },
    /// A version was installed or removed.
    RunnersChanged,
}
/// How the owner shows the manager in this frame.
#[derive(Clone, Copy)]
pub struct Page<'a> {
    pub i18n: &'a Translations,
    pub scale: f32,
    pub scan_steam: bool,
}
impl Page<'_> {
    fn text(&self, key: &str) -> String {
        self.i18n.section("ui-proton-distribution-cards", key)
    }
}
#[derive(Clone)]
pub enum Confirmation {
    Steam,
    Remove { family: Family, version: String },
}
/// Downloads, updates and removes Protons, for the settings and for the installer.
pub struct Manager {
    services: DesktopServices,
    pub loaded: bool,
    pub material: crate::widgets::dialog::Material,
    pub cards: [CardState; 5],
    pub active: Option<Family>,
    pub progress: Option<Progress>,
    pub progress_family: Option<Family>,
    /// The same progress, for a button.
    pub(crate) transfer: Transfer,
    /// The download was asked by another page, and none has to stay open for it.
    background: bool,
    /// The pointer is over the button with the progress, which then offers to cancel.
    pub(crate) stopping: bool,
    pub cancelling: bool,
    pub removing: bool,
    pub operations: Operations,
    pub confirmation: Option<Confirmation>,
    pub focus: [FocusHandle; 2],
    pub steam_focus: FocusHandle,
}
impl EventEmitter<Event> for Manager {}
impl Manager {
    pub fn new(services: DesktopServices, cx: &mut App) -> Self {
        Self {
            services,
            loaded: false,
            material: Default::default(),
            cards: std::array::from_fn(|_| CardState::default()),
            active: None,
            progress: None,
            progress_family: None,
            transfer: Transfer::default(),
            background: false,
            stopping: false,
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
    /// Whether the page showing the manager must stay open.
    pub fn blocks(&self) -> bool {
        self.busy() && !self.background || self.confirmation.is_some()
    }
}
impl Drop for Manager {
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
impl Manager {
    pub fn intro(page: Page, cx: &App) -> Div {
        div()
            .mb(px(12.))
            .max_w(px(760.))
            .child(
                div()
                    .text_size(px(17. * page.scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .mb(px(6.))
                    .child(page.i18n.section("preferences", "distribution")),
            )
            .child(copy(
                cx,
                page.i18n.section(
                    "ui-preference-pages",
                    "install_your_preferred_version_then_select_it_in_each_game_s_options",
                ),
                14. * page.scale,
            ))
    }
    pub fn grid(&self, page: Page, columns: u16, cx: &mut Context<Self>) -> Div {
        div()
            .grid()
            .grid_cols(columns)
            .flex_shrink_0()
            .gap(px(12.))
            .children(DISTRIBUTIONS.iter().map(|d| self.proton_card(d, page, cx)))
    }
    pub fn steam_options(&self, page: Page, cx: &mut Context<Self>) -> Div {
        let scan = page.scan_steam;
        let steam_switch = div()
            .id("protons-steam-scan")
            .debug_selector(|| "protons-steam-scan".into())
            .track_focus(&self.steam_focus)
            .focusable()
            .max_w(px(430.))
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor_pointer()
            .when(self.busy(), |s| s.opacity(0.5))
            .child(
                div()
                    .w(px(40.))
                    .h(px(23.))
                    .rounded_full()
                    .border_1()
                    .border_color(rgba(0xffffff33))
                    .bg(if page.scan_steam {
                        rgb(palette(cx).accent)
                    } else {
                        rgba(0xffffff1f)
                    })
                    .child(
                        div()
                            .size(px(17.))
                            .m(px(2.))
                            .ml(px(if page.scan_steam {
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
                            .text_size(px(14. * page.scale))
                            .child(page.i18n.section("preferences", "steamScan")),
                    )
                    .child(copy(
                        cx,
                        page.i18n.section("preferences", "steamHint"),
                        12. * page.scale,
                    )),
            )
            .on_click(cx.listener(move |s, _, _, cx| s.toggle_steam_runners(scan, cx)))
            .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    s.toggle_steam_runners(scan, cx);
                    cx.stop_propagation();
                }
            }));
        div()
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
                            .text_size(px(15. * page.scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(page.i18n.section("preferences", "steam")),
                    )
                    .child(copy(
                        cx,
                        page.i18n.section(
                            "ui-preference-pages",
                            "include_versions_already_installed_by_steam_among_your_game_s_options",
                        ),
                        13. * page.scale,
                    )),
            )
            .child(steam_switch)
    }
}

/// The manager of the launcher, which saves its choices and announces its updates.
pub fn attach(services: &DesktopServices, cx: &mut Context<Shell>) -> Entity<Manager> {
    let manager = cx.new(|cx| Manager::new(services.clone(), cx));
    cx.observe(&manager, |_, _, cx| cx.notify()).detach();
    cx.subscribe(&manager, |shell, _, event, cx| match event {
        Event::ScanSteam(enabled) => {
            let mut next = shell.preferences.clone();
            next.scan_steam_protons = *enabled;
            match shell.services.save_preferences(&next) {
                Ok(()) => {
                    shell.preferences = next;
                    shell.refresh_installation_runners(cx);
                }
                Err(error) => shell.message = Some(error),
            }
            cx.notify();
        }
        Event::Checked { family, update } => {
            let target = match family {
                Family::GeProton => "ge-proton",
                Family::CachyosProton => "cachyos-proton",
                _ => return,
            };
            shell.notify_component_update(target, update.as_deref(), cx);
        }
        Event::RunnersChanged => shell.refresh_installation_runners(cx),
    })
    .detach();
    manager
}

impl Shell {
    fn proton_page(&self) -> Page<'_> {
        Page {
            i18n: &self.i18n,
            scale: self.preferences.scale,
            scan_steam: self.preferences.scan_steam_protons,
        }
    }
    pub fn proton_confirmation_layer(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let page = self.proton_page();
        self.protons
            .update(cx, |manager, cx| manager.confirmation_layer(page, window, cx))
    }
    pub fn protons_screen(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let scale = self.preferences.scale;
        let width =
            (f32::from(window.bounds().size.width) - self.sidebar_frame.slot - 66.).min(1424.);
        let columns = if width <= 780. { 1 } else { 2 };
        let back = self.installation_layout.is_away().then(|| {
            button(cx, "protons-back", self.i18n.section("installation-steps", "back_to_form"))
                .debug_selector(|| "protons-back".into())
                .mt(px(12.))
                .on_click(cx.listener(|shell, _, _, cx| shell.navigate(crate::navigation::Route::Install, cx)))
        });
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
            )))
            .children(back.map(|back| div().flex().child(back)));
        let page = self.proton_page();
        let intro = Manager::intro(page, cx);
        let (steam, grid) = self.protons.update(cx, |manager, cx| {
            (manager.steam_options(page, cx), manager.grid(page, columns, cx))
        });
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
