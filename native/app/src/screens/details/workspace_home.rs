//! Home shortcuts and installed add-on cards, sharing the Hub's project metadata and artwork.
use super::{workspace::Tab, *};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum HomeSection {
    #[default]
    Addons,
    Overview,
    Options,
    Reset,
}

impl Shell {
    /// Opens the page of the game at its add-ons, whatever was open in it before.
    pub(crate) fn open_game_addons(&mut self, index: usize, cx: &mut Context<Self>) {
        self.library_open(index, cx);
        self.restore_detail_workspace();
        self.select_home_section(HomeSection::Addons, cx);
    }

    pub(super) fn select_home_section(&mut self, section: HomeSection, cx: &mut Context<Self>) {
        if self
            .details_runtime
            .addon_panel
            .as_ref()
            .is_some_and(|p| p.panel.read(cx).busy())
        {
            return;
        }
        self.details_runtime
            .workspace
            .open(Tab::Core(GameTab::Home));
        self.tab = GameTab::Home;
        self.details_runtime.home_section = section;
        self.details_runtime.workspace.addon = None;
        self.details_runtime.addon_fullscreen = false;
        self.details_runtime.motion.browsing = None;
        self.details_runtime.dismiss_dropdown();
        self.details_runtime.settings.confirm_reset = None;
        self.details_runtime
            .scrollbar
            .scroll
            .set_offset(point(px(0.), px(0.)));
        self.save_detail_workspace(cx);
        cx.notify();
    }

    pub(super) fn game_details_home(
        &mut self,
        surface_width: f32,
        horiz_pad: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = palette(cx);
        let supports_options = self
            .details_runtime
            .selected
            .as_ref()
            .is_some_and(|g| g.info.launcher == "PeliGames" || g.external_id.is_some());
        let reserved = self
            .details_runtime
            .metadata
            .as_ref()
            .is_some_and(|m| m.copy.reserved());
        let active_section = self.details_runtime.home_section;
        let items = [
            (
                HomeSection::Addons,
                "hub-puzzle",
                "Add-ons".to_string(),
                "details-home-Addons",
            ),
            (
                HomeSection::Overview,
                "menu-document",
                self.game_tab_label(GameTab::Overview),
                "details-home-Overview",
            ),
            (
                HomeSection::Options,
                "settings",
                self.game_tab_label(GameTab::Options),
                "details-home-Options",
            ),
            (
                HomeSection::Reset,
                "repair",
                self.game_tab_label(GameTab::Reset),
                "details-home-Reset",
            ),
        ];
        let total = items.len();
        let mut strip = div()
            .id("details-home-shortcuts")
            .debug_selector(|| "details-home-shortcuts".into())
            .flex()
            .items_center()
            .gap(px(0.))
            .rounded_bl(px(14.))
            .rounded_br(px(14.))
            .border_l_1()
            .border_r_1()
            .border_b_1()
            .border_color(colors.line)
            .bg(super::material::panel_background(colors))
            .when(!colors.opaque, |d| d.backdrop_blur(px(colors.panel_blur)));
        for (index, (section, mark, label, selector)) in items.into_iter().enumerate() {
            let enabled = !reserved || matches!(section, HomeSection::Addons | HomeSection::Overview);
            let active = active_section == section;
            let tile = self
                .detail_shortcut(
                    selector.to_string(),
                    label,
                    enabled,
                    active,
                    mark,
                    index == 0,
                    index + 1 == total,
                    cx,
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    if enabled {
                        s.select_home_section(section, cx);
                    }
                }))
                .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
                    if enabled && matches!(e.keystroke.key.as_str(), "enter" | "space") {
                        s.select_home_section(section, cx);
                        cx.stop_propagation();
                    }
                }));
            strip = strip.child(tile);
        }
        let shortcuts = div()
            .w_full()
            .flex()
            .justify_center()
            .child(strip);
        let body_width = (surface_width - 2. * horiz_pad).max(200.);
        let section_body = match active_section {
            HomeSection::Addons => {
                let columns = ((body_width + 14.) / 274.).floor().clamp(1., 4.) as usize;
                let card_width = ((body_width - 14. * columns.saturating_sub(1) as f32)
                    / columns as f32)
                    .max(1.);
                let mut addons = div()
                    .id("details-home-addon-cards")
                    .debug_selector(|| "details-home-addon-cards".into())
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(14.));
                let installed = self.installed_detail_addons();
                let none = installed.is_empty() && self.hub.overview.is_some();
                for manifest in installed {
                    addons =
                        addons.child(self.detail_addon_card(&manifest, card_width, !reserved, cx));
                }
                let error = self.addon_overview_error().map(str::to_owned);
                div()
                    .w_full()
                    .min_w_0()
                    .px(px(horiz_pad))
                    .pt(px(22.))
                    .pb(px(28.))
                    .child(addons)
                    .when(none, |d| {
                        let empty = self.i18n.section("addons", "game_without_addons");
                        d.child(
                            div()
                                .debug_selector(|| "details-home-no-addons".into())
                                .text_center()
                                .text_color(rgb(colors.muted))
                                .child(empty),
                        )
                    })
                    .when(self.hub.overview.is_none() && error.is_none(), |d| {
                        d.child(div().text_color(rgb(colors.muted)).child(self.i18n.section("addons", "loading")))
                    })
                    .when_some(error, |d, e| {
                        d.child(div().mt(px(16.)).text_color(rgb(colors.muted)).child(e))
                    })
                    .into_any_element()
            }
            HomeSection::Overview => div()
                .w_full()
                .min_w_0()
                .px(px(horiz_pad))
                .pt(px(20.))
                .pb(px(28.))
                .child(self.game_overview(body_width, cx))
                .into_any_element(),
            HomeSection::Options => {
                if supports_options {
                    self.game_options_workspace(surface_width, None, window, cx)
                } else {
                    div()
                        .w_full()
                        .min_w_0()
                        .px(px(horiz_pad))
                        .pt(px(20.))
                        .pb(px(28.))
                        .child(self.unsupported_launcher_panel(GameTab::Options, cx))
                        .into_any_element()
                }
            }
            HomeSection::Reset => {
                let inner = self.game_reset_workspace(supports_options, cx);
                div()
                    .w_full()
                    .min_w_0()
                    .px(px(horiz_pad))
                    .pt(px(20.))
                    .pb(px(28.))
                    .child(inner)
                    .into_any_element()
            }
        };
        div()
            .id("details-home")
            .debug_selector(|| "details-home".into())
            .w_full()
            .min_w_0()
            .flex_1()
            .flex()
            .flex_col()
            .child(shortcuts)
            .child(section_body)
            .into_any_element()
    }
    fn detail_shortcut(
        &mut self,
        id: String,
        label: String,
        enabled: bool,
        active: bool,
        mark: &'static str,
        is_first: bool,
        is_last: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let colors = palette(cx);
        let handle = self.detail_control(&id, cx);
        let hover_key = format!("shortcut-hover-{id}");
        let hover = self.detail_hover_amount(&hover_key, 0.14);
        let accent = Hsla::from(rgb(colors.accent));
        let text_col = if active {
            Hsla::from(rgb(colors.text))
        } else {
            Hsla::from(rgb(colors.muted))
                .blend(Hsla::from(rgb(colors.text)).opacity(hover))
        };
        let icon_col = if active {
            accent
        } else {
            Hsla::from(rgb(colors.muted))
                .blend(accent.opacity(0.85 * hover))
        };
        let bg = if active {
            accent.opacity(0.22 + 0.06 * hover)
        } else {
            accent.opacity(0.16 * hover)
        };
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || id.clone())
            .track_focus(&handle)
            .h(px(36.))
            .px(px(16.))
            .when(is_first, |d| d.rounded_bl(px(13.)))
            .when(is_last, |d| d.rounded_br(px(13.)))
            .bg(bg)
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.8 * self.preferences.scale))
            .font_weight(if active {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(text_col)
            .when(!enabled, |d| d.opacity(0.4))
            .when(enabled, |d| {
                d.cursor_pointer().on_hover(cx.listener(move |s, over, _, cx| {
                    s.set_detail_hover(&hover_key, *over, cx);
                }))
            })
            .child(
                icon(cx, mark)
                    .size(px(15.))
                    .flex_shrink_0()
                    .text_color(icon_col),
            )
            .child(div().whitespace_nowrap().child(label))
    }
    fn detail_addon_card(
        &mut self,
        manifest: &peligames_addon_kit::manifest::Manifest,
        width: f32,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let colors = palette(cx);
        let category = peligames_desktop::addons::category(manifest);
        let accent = Hsla::from(rgb(match category {
            "frame-generation" => 0x9b80e5,
            "captures" => 0x5abea8,
            _ => colors.accent,
        }));
        let key = format!("details-home-addon-{}", manifest.id);
        let focus = self.detail_control(&key, cx);
        let id = manifest.id.clone();
        let keyboard_id = id.clone();
        let page = self.hub_addon_presentation(&manifest.id);
        let language = &self.preferences.language;
        let summary = page
            .as_ref()
            .and_then(|page| peligames_addon_kit::storefront::localized(&page.summary, language))
            .cloned()
            .unwrap_or_else(|| crate::screens::hub::addon_description(manifest, language));
        let icon = page.as_ref().and_then(|page| page.icon.as_deref());
        let mark = self.hub_addon_icon(&manifest.id, icon, 44., cx);
        let title_el = self.addon_title_with_bubble(
            format!("details-card-title-{}", manifest.id),
            manifest.name.clone(),
            cx,
        );
        div()
            .id(SharedString::from(key.clone()))
            .debug_selector(move || key.clone())
            .track_focus(&focus)
            .w(px(width))
            .h(px(118.))
            .min_w_0()
            .p(px(12.))
            .rounded(px(14.))
            .border_1()
            .border_color(colors.line)
            .bg(super::material::panel_background(colors))
            .when(!colors.opaque, |d| d.backdrop_blur(px(colors.panel_blur)))
            .text_color(rgb(colors.text))
            .when(!enabled, |d| d.opacity(0.45))
            .when(enabled, |d| {
                d.cursor_pointer()
                    .hover(|h| h.border_color(accent.opacity(0.46)))
            })
            .flex()
            .flex_col()
            .items_start()
            .justify_start()
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(mark)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(title_el)
                            .child(
                                div()
                                    .mt(px(4.))
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .text_size(px(10.08))
                                    .text_color(rgb(colors.muted))
                                    .child(
                                        div()
                                            .px(px(6.))
                                            .py(px(2.))
                                            .rounded(px(5.))
                                            .border_1()
                                            .border_color(accent.opacity(0.16))
                                            .bg(accent.opacity(0.05))
                                            .child(self.i18n.section("addons", category)),
                                    )
                                    .child(format!("v{}", manifest.version)),
                            ),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .mt(px(8.))
                    .flex_1()
                    .line_clamp(2)
                    .text_ellipsis()
                    .text_size(px(12.))
                    .line_height(relative(1.45))
                    .text_color(rgb(colors.muted))
                    .child(summary),
            )
            .on_click(cx.listener(move |s, _, _, cx| {
                if enabled {
                    s.select_detail_tab(Tab::Addon(id.clone()), cx);
                }
            }))
            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
                if enabled && matches!(e.keystroke.key.as_str(), "enter" | "space") {
                    s.select_detail_tab(Tab::Addon(keyboard_id.clone()), cx);
                    cx.stop_propagation();
                }
            }))
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests {
    use crate::{navigation::GameTab, state::Shell};
    use gpui::{Modifiers, TestAppContext, px, size};
    #[gpui::test]
    fn home_uses_installed_addon_cards_and_opens_existing_tab(cx: &mut TestAppContext) {
        let (root, host) = super::super::tests::fixture("home-addon-cards");
        let mut snapshot = host.addon_overview().unwrap();
        let manifest: peligames_addon_kit::manifest::Manifest =
            serde_json::from_str(include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../addons/optiscaler/manifest.native.json"
            )))
            .unwrap();
        let version = manifest.version.clone();
        snapshot.state.addons.insert(
            manifest.id.clone(),
            peligames_addon_kit::registry::Installed {
                enabled: true,
                selected: Some(version.clone()),
                versions: std::collections::BTreeMap::from([(
                    version,
                    peligames_addon_kit::registry::InstalledVersion {
                        local: true,
                        manifest,
                        archive_sha256: String::new(),
                        contents_sha256: String::new(),
                        consumers: Default::default(),
                    },
                )]),
            },
        );
        let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
        view.update(cx, |s, cx| {
            s.preferences.reduce_motion = true;
            s.library_runtime.loaded = true;
            s.hub.overview = Some(snapshot);
            cx.notify();
        });
        cx.update(|w, _| w.activate_window());
        cx.simulate_resize(size(px(1280.), px(1000.)));
        cx.run_until_parked();
        let cover = cx.debug_bounds("library-cover-0").unwrap();
        cx.simulate_click(cover.center(), Modifiers::default());
        cx.run_until_parked();
        for width in [1280., 960.] {
            cx.simulate_resize(size(px(width), px(1000.)));
            cx.run_until_parked();
            let card = cx.debug_bounds("details-home-addon-optiscaler").unwrap();
            assert!(card.size.width > px(200.) && card.size.width < px(420.));
            assert!(cx.debug_bounds("details-home-project-optiscaler").is_none());
        }
        let card = cx.debug_bounds("details-home-addon-optiscaler").unwrap();
        cx.simulate_click(card.center(), Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).tab, GameTab::Addon));
        assert!(cx.debug_bounds("game-addon-tab-optiscaler").is_some());
        let home = cx.debug_bounds("game-tab-Home").unwrap();
        cx.simulate_click(home.center(), Modifiers::default());
        cx.run_until_parked();
        let card = cx.debug_bounds("details-home-addon-optiscaler").unwrap();
        cx.simulate_click(card.center(), Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).details_runtime.workspace.opened.len(), 2));
        std::fs::remove_dir_all(root).unwrap();
    }
}
