//! Per-game browser-style navigation. Closing a tab never uninstalls or disables a feature.
use super::*;
use peligames_addon_kit::manifest::{Manifest, Target};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    Core(GameTab),
    Addon(String),
}
#[derive(Default)]
pub(super) struct Workspace {
    pub(super) opened: Vec<Tab>,
    pub(super) addon: Option<String>,
    pub(super) restored: bool,
    dragging: Option<Tab>,
    drag_left: f32,
    pub(super) rail_motion: super::tab_drag::RailMotion,
}
impl Workspace {
    pub(super) fn open(&mut self, tab: Tab) {
        if !self.opened.contains(&tab) {
            self.opened.push(tab);
        }
    }
    fn reorder(&mut self, source: &Tab, target: &Tab, after: bool) -> bool {
        if source == target || *source == Tab::Core(GameTab::Home) {
            return false;
        }
        let Some(from) = self.opened.iter().position(|tab| tab == source) else {
            return false;
        };
        if !self.opened.contains(target) {
            return false;
        }
        let moved = self.opened.remove(from);
        let target_index = self.opened.iter().position(|tab| tab == target).unwrap();
        let insert = (target_index + usize::from(after))
            .max(1)
            .min(self.opened.len());
        self.opened.insert(insert, moved);
        from != insert
    }
    fn remove(&mut self, tab: &Tab) -> Option<Tab> {
        if *tab == Tab::Core(GameTab::Home) {
            return None;
        }
        let index = self.opened.iter().position(|item| item == tab)?;
        self.opened.remove(index);
        Some(self.opened[index.saturating_sub(1)].clone())
    }
}
pub(super) fn is_home_subtab(tab: GameTab) -> bool {
    matches!(
        tab,
        GameTab::Overview | GameTab::Options | GameTab::Advanced | GameTab::Reset
    )
}

impl Shell {
    pub(super) fn installed_detail_addons(&self) -> Vec<Manifest> {
        self.hub
            .overview
            .as_ref()
            .map(|o| {
                o.state
                    .addons
                    .values()
                    .filter(|i| i.enabled)
                    .filter_map(|i| i.selected.as_ref().and_then(|v| i.versions.get(v)))
                    .map(|v| &v.manifest)
                    .filter(|m| {
                        peligames_desktop::addons::has_native_ui(m)
                            && m.contributions.iter().any(|c| {
                                matches!(
                                    c.target,
                                    Target::GameMods
                                        | Target::GameFrameGeneration
                                        | Target::GameCaptures
                                        | Target::GameOverview
                                        | Target::GameMonitoring
                                )
                            })
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
    pub(super) fn prepare_detail_workspace(&mut self, cx: &mut Context<Self>) {
        self.details_runtime
            .workspace
            .open(Tab::Core(GameTab::Home));
        if self.tab == GameTab::Addon && self.details_runtime.workspace.addon.is_none() {
            self.tab = GameTab::Home;
        }
        if self.tab != GameTab::Addon {
            self.details_runtime.workspace.addon = None;
            if !is_home_subtab(self.tab) {
                self.details_runtime.workspace.open(Tab::Core(self.tab));
            }
        }
        self.details_runtime
            .workspace
            .opened
            .retain(|tab| !matches!(tab, Tab::Core(core) if is_home_subtab(*core)));
        if self.hub.overview.is_some() {
            let available = self.installed_detail_addons();
            self.details_runtime
                .workspace
                .opened
                .retain(|tab| match tab {
                    Tab::Core(_) => true,
                    Tab::Addon(id) => available.iter().any(|m| m.id == *id),
                });
            if self.tab == GameTab::Addon
                && !self
                    .details_runtime
                    .workspace
                    .opened
                    .contains(&self.selected_detail_tab())
            {
                self.select_detail_tab(Tab::Core(GameTab::Home), cx);
            }
        }
        self.preload_addon_overview(cx);
    }
    pub(super) fn selected_detail_tab(&self) -> Tab {
        if self.tab == GameTab::Addon {
            if let Some(id) = &self.details_runtime.workspace.addon {
                return Tab::Addon(id.clone());
            }
        }
        Tab::Core(self.tab)
    }
    pub(super) fn select_detail_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.details_runtime.addon_panel.as_ref().is_some_and(|p|p.panel.read(cx).busy()){return;}
        if let Tab::Core(core) = tab
            && is_home_subtab(core)
        {
            let section = match core {
                GameTab::Overview => workspace_home::HomeSection::Overview,
                GameTab::Options => workspace_home::HomeSection::Options,
                GameTab::Advanced => {
                    self.details_runtime.settings.options_category =
                        settings_state::OptionsCategory::Advanced;
                    workspace_home::HomeSection::Options
                }
                GameTab::Reset => workspace_home::HomeSection::Reset,
                _ => workspace_home::HomeSection::Addons,
            };
            self.select_home_section(section, cx);
            return;
        }
        self.details_runtime.workspace.open(tab.clone());
        if let Some(index) = self
            .details_runtime
            .workspace
            .opened
            .iter()
            .position(|item| *item == tab)
        {
            self.details_runtime.tabs_scroll.scroll_to_item(index);
        }
        match tab {
            Tab::Core(tab) => {
                self.tab = tab;
                self.details_runtime.workspace.addon = None;
                self.details_runtime.addon_fullscreen = false;
                self.details_runtime.motion.browsing = None;
            }
            Tab::Addon(id) => {
                let restored_fullscreen = self
                    .details_runtime
                    .addon_panel
                    .as_ref()
                    .is_some_and(|mounted| {
                        let panel = mounted.panel.read(cx);
                        panel.addon_id() == id && panel.is_fullscreen()
                    });
                self.tab = GameTab::Addon;
                self.details_runtime.workspace.addon = Some(id);
                self.details_runtime.addon_fullscreen = restored_fullscreen;
                self.details_runtime.motion.browsing = None;
            }
        }
        self.details_runtime.dismiss_dropdown();
        self.details_runtime.settings.confirm_reset = None;
        self.details_runtime
            .scrollbar
            .scroll
            .set_offset(point(px(0.), px(0.)));
        self.save_detail_workspace(cx);
        cx.notify();
    }
    fn close_detail_tab(&mut self, tab: &Tab, w: &mut Window, cx: &mut Context<Self>) {
        let active = self.selected_detail_tab() == *tab;
        if let Some(fallback) = self.details_runtime.workspace.remove(tab) {
            if active {
                self.select_detail_tab(fallback, cx);
            }
            let handle = self.workspace_focus(&self.selected_detail_tab(), cx);
            w.focus(&handle);
            self.save_detail_workspace(cx);
            cx.notify();
        }
    }
    fn workspace_focus(&mut self, tab: &Tab, cx: &mut Context<Self>) -> FocusHandle {
        match tab {
            Tab::Core(tab) => self
                .details_runtime
                .tabs
                .entry(*tab)
                .or_insert_with(|| cx.focus_handle())
                .clone(),
            Tab::Addon(id) => self.detail_control(&format!("game-addon-tab-{id}"), cx),
        }
    }
    fn workspace_label(&self, tab: &Tab) -> String {
        match tab {
            Tab::Core(tab) => self.game_tab_label(*tab),
            Tab::Addon(id) => self
                .installed_detail_addons()
                .iter()
                .find(|m| m.id == *id)
                .map(|m| {
                    if m.contributions.iter().any(|c| c.target == Target::GameMonitoring) {
                        self.i18n.modern("monitoringPage")
                    } else {
                        m.name.clone()
                    }
                })
                .unwrap_or_else(|| id.clone()),
        }
    }
    fn workspace_mark(&mut self, tab: &Tab, cx: &mut Context<Self>) -> AnyElement {
        let colors = palette(cx);
        let head = self.details_runtime.head_scale;
        if let Tab::Addon(id) = tab {
            let icon_source = self.hub_addon_presentation(id).and_then(|page| page.icon);
            return self.hub_addon_icon(id, icon_source.as_deref(), 25. * head, cx);
        }
        let mark = match tab {
            Tab::Core(GameTab::Home) => "details-home",
            Tab::Core(GameTab::Overview) => "menu-document",
            Tab::Core(GameTab::Options) => "menu-settings",
            Tab::Core(GameTab::Advanced) => "sliders",
            Tab::Core(GameTab::Reset) => "repair",
            _ => "hub-puzzle",
        };
        icon(cx, mark)
            .size(px(15. * head))
            .text_color(rgb(if *tab == self.selected_detail_tab() {
                colors.accent
            } else {
                colors.muted
            }))
            .into_any_element()
    }
    pub(super) fn game_workspace_tabs(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let selected = self.selected_detail_tab();
        let tabs = self.details_runtime.workspace.opened.clone();
        let reserved = self
            .details_runtime
            .metadata
            .as_ref()
            .is_some_and(|m| m.copy.reserved());
        let colors = palette(cx);
        let head = self.details_runtime.head_scale;
        let mut row = div()
            .id("game-tabs-row")
            .flex_1()
            .min_w_0()
            .flex()
            .gap(px(6.))
            .pt(px(3.))
            .pb(px(8.))
            .overflow_x_scroll()
            .track_scroll(&self.details_runtime.tabs_scroll)
            .child(crate::widgets::hint::anchor(
                self.details_runtime.anchor_cell("workspace-rail"),
            ))
            .on_drag_move(cx.listener(
                |s, event: &DragMoveEvent<super::tab_drag::TabDrag>, _, cx| {
                    let drag = event.drag(cx).clone();
                    if !Arc::ptr_eq(&drag.request, &s.details_runtime.request) {
                        return;
                    }
                    s.details_runtime.workspace.dragging = Some(drag.tab.clone());
                    s.details_runtime.workspace.drag_left =
                        f32::from(drag.bounds(event.event.position).left());
                    let Some(index) = s
                        .details_runtime
                        .workspace
                        .opened
                        .iter()
                        .position(|tab| *tab == drag.tab)
                    else {
                        return;
                    };
                    let before: Vec<_> = s
                        .details_runtime
                        .workspace
                        .opened
                        .iter()
                        .map(|tab| {
                            (
                                tab.clone(),
                                s.details_runtime
                                    .anchor_cell(&format!("workspace-drop-{tab:?}"))
                                    .get(),
                            )
                        })
                        .collect();
                    let center = event
                        .event
                        .position
                        .x
                        .clamp(drag.home.get().right(), drag.rail.get().right());
                    let target = if index > 1 && center < before[index - 1].1.center().x {
                        Some((before[index - 1].0.clone(), false))
                    } else if index + 1 < before.len() && center > before[index + 1].1.center().x {
                        Some((before[index + 1].0.clone(), true))
                    } else {
                        None
                    };
                    if let Some((target, after)) = target {
                        if s.details_runtime
                            .workspace
                            .reorder(&drag.tab, &target, after)
                        {
                            let opened = s.details_runtime.workspace.opened.clone();
                            s.details_runtime.workspace.rail_motion.retarget(
                                &before,
                                &opened,
                                &drag.tab,
                                s.preferences.reduce_motion,
                            );
                            s.details_runtime.dismiss_dropdown();
                        }
                    }
                    cx.notify();
                },
            ))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    if s.details_runtime.workspace.dragging.take().is_some() {
                        s.save_detail_workspace(cx);
                    }
                    cx.notify();
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    if s.details_runtime.workspace.dragging.take().is_some() {
                        s.save_detail_workspace(cx);
                    }
                    cx.notify();
                }),
            )
            .on_scroll_wheel(cx.listener(|s, event: &ScrollWheelEvent, _, cx| {
                let maximum = f32::from(s.details_runtime.tabs_scroll.max_offset().width);
                if maximum <= 1. {
                    return;
                }
                let delta = event.delta.pixel_delta(px(16.));
                let step = if f32::from(delta.x).abs() > 0.1 {
                    -f32::from(delta.x)
                } else {
                    -f32::from(delta.y)
                };
                let current = -f32::from(s.details_runtime.tabs_scroll.offset().x);
                s.details_runtime
                    .tabs_scroll
                    .set_offset(point(px(-(current + step).clamp(0., maximum)), px(0.)));
                cx.notify();
                cx.stop_propagation();
            }));
        for (index, tab) in tabs.iter().enumerate() {
            let active = selected == *tab;
            let enabled = !reserved || matches!(tab, Tab::Core(GameTab::Home | GameTab::Overview));
            let label = self.workspace_label(tab);
            let target_bounds = self
                .details_runtime
                .anchor_cell(&format!("workspace-drop-{tab:?}"));
            let measured_target = target_bounds.clone();
            let drag = super::tab_drag::TabDrag::new(
                tab.clone(),
                self.details_runtime.request.clone(),
                label.clone(),
                target_bounds,
                self.details_runtime.anchor_cell("workspace-rail"),
                self.details_runtime
                    .anchor_cell("workspace-drop-Core(Home)"),
            );
            let handle = self.workspace_focus(tab, cx);
            let key = match tab {
                Tab::Core(tab) => format!("game-tab-{tab:?}"),
                Tab::Addon(id) => format!("game-addon-tab-{id}"),
            };
            if active {
                self.details_runtime
                    .controls
                    .borrow_mut()
                    .insert(key.clone(), handle.clone());
                if !self.details_runtime.order.borrow().contains(&key) {
                    self.details_runtime.order.borrow_mut().push(key.clone());
                }
            }
            let click = tab.clone();
            let keyboard = tabs.clone();
            let close = tab.clone();
            let closable = *tab != Tab::Core(GameTab::Home);
            let hover_key = format!("workspace-tab-{tab:?}");
            let hover = self.detail_hover_amount(&hover_key, 0.18);
            let lift = if self.preferences.reduce_motion {
                0.
            } else {
                3. * hover
            };
            let close_key = format!("workspace-close-{tab:?}");
            let close_hover = self.detail_hover_amount(&close_key, 0.12);
            let selection =
                self.detail_selection_amount(&format!("workspace-selected-{tab:?}"), active, 0.16);
            let surface = Hsla::from(super::material::panel_background(colors));
            let tint = Hsla::from(rgb(colors.accent));
            let (selected_text, underline) = neon::selected_tab(colors.text, tint, cx);
            let top = surface.blend(Hsla::from(rgb(0xffffff)).opacity(if colors.light {
                0.02
            } else {
                0.035
            }));
            let bottom =
                surface.blend(tint.opacity(0.16 * selection + 0.025 * hover * (1. - selection)));
            let is_addon_tab = matches!(tab, Tab::Addon(_));
            let mark = self.workspace_mark(tab, cx);
            let display_label = if label.chars().count() > 22 {
                let mut s: String = label.chars().take(21).collect();
                s = s.trim_end().to_string();
                s.push('…');
                s
            } else {
                label.clone()
            };
            let pill = div()
                .id(SharedString::from(key.clone()))
                .debug_selector(move || key.clone())
                .track_focus(&handle)
                .tab_index(if active { 0 } else { -1 })
                .flex_shrink_0()
                .relative()
                .top(px(
                    if self.details_runtime.workspace.dragging.as_ref() == Some(tab) {
                        0.
                    } else {
                        -lift
                    },
                ))
                .left(px(
                    if self.details_runtime.workspace.dragging.as_ref() == Some(tab) {
                        self.details_runtime.workspace.drag_left
                            - f32::from(measured_target.get().left())
                    } else if self.preferences.reduce_motion {
                        0.
                    } else {
                        self.details_runtime.workspace.rail_motion.offset(tab)
                    },
                ))
                .min_w(px(if closable { 124. } else { 94. } * head))
                .max_w(px(236. * head))
                .h(px(38. * head))
                .pl(px(7. * head))
                .pr(px(if closable { 6. } else { 12. } * head))
                .rounded(px(12. * head))
                .border_1()
                .border_color(
                    tint.opacity(0.08 + 0.4 * selection + 0.13 * hover * (1. - selection)),
                )
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(top, 0.),
                    linear_color_stop(bottom, 1.),
                ))
                .when(!colors.opaque, |d| d.backdrop_blur(px(colors.panel_blur)))
                .when(active || hover > 0.001, |d| {
                    d.shadow(vec![BoxShadow {
                        color: Hsla::from(rgb(0x000000)).opacity(if colors.light {
                            0.08 + 0.08 * hover
                        } else {
                            0.20 + 0.12 * hover
                        }),
                        offset: point(px(0.), px(2. + 2. * hover)),
                        blur_radius: px(7. + 3. * hover),
                        spread_radius: px(-2.),
                    }])
                })
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(13. * self.details_scale()))
                .text_color(rgb(if active { selected_text } else { colors.muted }))
                .when(!enabled, |d| d.opacity(0.45))
                .when(enabled, |d| d.cursor_pointer())
                .child(
                    if is_addon_tab {
                        div().flex_shrink_0().child(mark)
                    } else {
                        div()
                            .size(px(25. * head))
                            .flex_shrink_0()
                            .rounded(px(8. * head))
                            .bg(tint.opacity(
                                0.025 + 0.095 * selection + 0.035 * hover * (1. - selection),
                            ))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(mark)
                    },
                )
                .when(
                    selection > 0.001
                        && self.details_runtime.workspace.dragging.as_ref() != Some(tab),
                    |d| {
                        d.child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .bottom(px(-8. - lift))
                                .h(px(2.))
                                .rounded_full()
                                .bg(underline.opacity(0.85 * selection)),
                        )
                    },
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(display_label),
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    if enabled {
                        s.select_detail_tab(click.clone(), cx);
                    }
                }))
                .on_key_down(cx.listener(move |s, e: &KeyDownEvent, w, cx| {
                    if !enabled {
                        return;
                    }
                    let next = match e.keystroke.key.as_str() {
                        "left" => (index + keyboard.len() - 1) % keyboard.len(),
                        "right" => (index + 1) % keyboard.len(),
                        "home" => 0,
                        "end" => keyboard.len() - 1,
                        "enter" | "space" => index,
                        "delete" | "backspace" => {
                            s.close_detail_tab(&keyboard[index], w, cx);
                            cx.stop_propagation();
                            return;
                        }
                        _ => return,
                    };
                    let target = keyboard[next].clone();
                    if reserved && !matches!(target, Tab::Core(GameTab::Home | GameTab::Overview)) {
                        return;
                    }
                    s.select_detail_tab(target.clone(), cx);
                    w.focus(&s.workspace_focus(&target, cx));
                    s.details_runtime.tabs_scroll.scroll_to_item(next);
                    cx.stop_propagation();
                }))
                .when(closable, |d| {
                    d.child(
                        div()
                            .id(SharedString::from(format!("close-detail-tab-{close:?}")))
                            .debug_selector(move || format!("close-detail-tab-{close:?}"))
                            .size(px(22. * head))
                            .flex_shrink_0()
                            .rounded(px(7. * head))
                            .bg(Hsla::from(rgb(colors.accent)).opacity(0.12 * close_hover))
                            .on_hover(cx.listener(move |s, over, _, cx| {
                                s.set_detail_hover(&close_key, *over, cx)
                            }))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(cx, "close").size(px(12. * head)).text_color(
                                Hsla::from(rgb(colors.text)).opacity(0.5 + 0.5 * close_hover),
                            ))
                            .on_click({
                                let tab = tab.clone();
                                cx.listener(move |s, _, w, cx| {
                                    s.close_detail_tab(&tab, w, cx);
                                    cx.stop_propagation();
                                })
                            }),
                    )
                });
            let pill = if self.preferences.reduce_motion {
                pill.into_any_element()
            } else {
                pill.with_animation(
                    SharedString::from(format!("workspace-enter-{tab:?}")),
                    Animation::new(std::time::Duration::from_millis(160)),
                    |tab, progress| {
                        let eased = 1. - (1. - progress).powi(3);
                        tab.opacity(0.78 + 0.22 * eased)
                    },
                )
                .into_any_element()
            };
            // Keep the pointer region fixed while only the tab's visual lifts.
            row =
                row.child(
                    div()
                        .id(SharedString::from(format!("workspace-hitbox-{tab:?}")))
                        .relative()
                        .h(px(38. * head))
                        .flex_shrink_0()
                        .when(closable, |d| {
                            d.on_drag(drag, |drag, grab, _, cx| {
                                drag.begin(grab);
                                cx.new(|_| drag.clone())
                            })
                        })
                        .on_drop(cx.listener(|s, drag: &super::tab_drag::TabDrag, _, cx| {
                            if Arc::ptr_eq(&drag.request, &s.details_runtime.request) {
                                s.details_runtime.workspace.dragging = None;
                                s.save_detail_workspace(cx);
                                cx.notify();
                                cx.stop_propagation();
                            }
                        }))
                        .on_hover(cx.listener(move |s, over, _, cx| {
                            s.set_detail_hover(&hover_key, *over, cx)
                        }))
                        .child(crate::widgets::hint::anchor(measured_target))
                        .child(pill),
                );
        }
        div()
            .id("game-details-tabs")
            .debug_selector(|| "game-details-tabs".into())
            .px(px(22.))
            .pt(px(5.))
            .border_b_1()
            .border_color(colors.line)
            .flex()
            .min_w_0()
            .child(row)
            .into_any_element()
    }

}
#[cfg(test)]
mod tests {
    use super::{GameTab, Tab, Workspace};
    #[test]
    fn reorder_handles_both_directions_without_moving_home_or_duplicating_tabs() {
        let home = Tab::Core(GameTab::Home);
        let options = Tab::Core(GameTab::Options);
        let addon = Tab::Addon("optiscaler".into());
        let mut workspace = Workspace::default();
        for tab in [&home, &options, &addon] {
            workspace.open(tab.clone());
        }
        assert!(workspace.reorder(&addon, &options, false));
        assert_eq!(
            workspace.opened,
            vec![home.clone(), addon.clone(), options.clone()]
        );
        assert!(workspace.reorder(&addon, &options, true));
        assert_eq!(
            workspace.opened,
            vec![home.clone(), options.clone(), addon.clone()]
        );
        assert!(!workspace.reorder(&home, &addon, true));
        assert!(!workspace.reorder(&addon, &addon, true));
        assert!(!workspace.reorder(&Tab::Addon("absent".into()), &options, false));
        assert!(workspace.reorder(&addon, &home, false));
        assert_eq!(workspace.opened, vec![home, addon, options]);
    }
    #[test]
    fn tabs_are_unique_and_closing_keeps_home_and_selects_neighbor() {
        let mut workspace = Workspace::default();
        let home = Tab::Core(GameTab::Home);
        let addon = Tab::Addon("optiscaler".into());
        workspace.open(home.clone());
        workspace.open(addon.clone());
        workspace.open(addon.clone());
        assert_eq!(workspace.opened.len(), 2);
        assert_eq!(workspace.remove(&home), None);
        assert_eq!(workspace.remove(&addon), Some(home.clone()));
        assert_eq!(workspace.opened, vec![home]);
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod interaction_tests {
    use crate::state::Shell;
    use gpui::{Modifiers, TestAppContext, px, size};

    fn install_test_detail_addons(snapshot: &mut peligames_desktop::addons::Overview) {
        for raw in [
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/src/test_fixtures/addons/optiscaler.json"
            )),
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/src/test_fixtures/addons/anr.json"
            )),
        ] {
            let manifest: peligames_addon_kit::manifest::Manifest =
                serde_json::from_str(raw).unwrap();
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
        }
    }

    #[gpui::test]
    fn dragging_reorders_real_tabs_and_preserves_active_page(cx: &mut TestAppContext) {
        use super::{GameTab, Tab};
        use gpui::{MouseButton, point};
        let (root, host) = super::super::tests::fixture("tab-reorder");
        let mut snapshot = host.addon_overview().unwrap();
        install_test_detail_addons(&mut snapshot);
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
        for selector in [
            "library-cover-0",
            "details-home-addon-optiscaler",
            "game-tab-Home",
            "details-home-addon-anr",
        ] {
            let target = cx.debug_bounds(selector).unwrap();
            cx.simulate_click(target.center(), Modifiers::default());
            cx.run_until_parked();
        }
        let initial = cx.debug_bounds("game-addon-tab-anr").unwrap();
        let source = initial.center();
        let target = cx.debug_bounds("game-addon-tab-optiscaler").unwrap();
        let destination = point(target.left() + px(8.), target.center().y);
        cx.simulate_mouse_down(source, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(
            point(source.x + px(12.), source.y),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        cx.run_until_parked();
        cx.simulate_mouse_move(destination, Some(MouseButton::Left), Modifiers::default());
        cx.run_until_parked();
        // Neighbors move before release, even when the pointer leaves the rail vertically.
        cx.update(|_, cx| {
            let shell = view.read(cx);
            assert_eq!(
                shell.details_runtime.workspace.opened[1],
                Tab::Addon("anr".into())
            );
        });
        let outside = point(destination.x, destination.y + px(160.));
        cx.simulate_mouse_move(outside, Some(MouseButton::Left), Modifiers::default());
        cx.run_until_parked();
        let painted = cx.debug_bounds("game-addon-tab-anr").unwrap();
        let home = cx.debug_bounds("game-tab-Home").unwrap();
        assert_eq!(
            painted.top(),
            initial.top(),
            "painted tab cannot follow the pointer vertically"
        );
        assert!(
            painted.left() >= home.right(),
            "painted tab cannot escape across Home"
        );
        cx.simulate_mouse_up(outside, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            let shell = view.read(cx);
            assert!(shell.details_runtime.workspace.dragging.is_none());
            assert_eq!(shell.tab, GameTab::Addon);
            assert_eq!(shell.details_runtime.workspace.addon.as_deref(), Some("anr"));
            assert_eq!(
                shell.details_runtime.workspace.opened,
                vec![
                    Tab::Core(GameTab::Home),
                    Tab::Addon("anr".into()),
                    Tab::Addon("optiscaler".into())
                ]
            );
        });
        std::fs::remove_dir_all(root).unwrap();
    }
    #[gpui::test]
    fn tabs_and_order_survive_new_shell_and_closed_tabs_stay_closed(cx: &mut TestAppContext) {
        use super::{GameTab, Tab};
        use super::super::{settings_state::OptionsCategory, workspace_home::HomeSection};
        let (root, host) = super::super::tests::fixture("workspace-persistence");
        let mut snapshot = host.addon_overview().unwrap();
        install_test_detail_addons(&mut snapshot);
        let (view, cx) =
            cx.add_window_view(|w, cx| Shell::new(host.clone(), root.join("home"), w, cx));
        view.update(cx, |s, cx| {
            s.preferences.reduce_motion = true;
            s.library_runtime.loaded = true;
            s.hub.overview = Some(snapshot.clone());
            cx.notify();
        });
        cx.update(|w, _| w.activate_window());
        cx.simulate_resize(size(px(1280.), px(1000.)));
        cx.run_until_parked();
        for selector in [
            "library-cover-0",
            "details-home-addon-optiscaler",
            "game-tab-Home",
            "details-home-addon-anr",
        ] {
            let bounds = cx.debug_bounds(selector).unwrap();
            cx.simulate_click(bounds.center(), Modifiers::default());
            cx.run_until_parked();
        }
        view.update(cx, |s, cx| {
            assert!(s.details_runtime.workspace.reorder(
                &Tab::Addon("anr".into()),
                &Tab::Addon("optiscaler".into()),
                false
            ));
            s.save_detail_workspace(cx);
        });
        let fresh = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
        let saved = fresh.preferences().unwrap();
        let snapshot_saved = saved.details_workspaces.values().next().unwrap();
        assert_eq!(
            snapshot_saved.opened,
            vec!["home", "addon:anr", "addon:optiscaler"]
        );
        assert_eq!(snapshot_saved.selected, "addon:anr");
        let (restored, cx) =
            cx.add_window_view(|w, cx| Shell::new(fresh.clone(), root.join("home"), w, cx));
        restored.update(cx, |s, cx| {
            s.library_runtime.loaded = true;
            s.hub.overview = Some(snapshot);
            s.details_runtime = super::super::State::for_game(s.games.first().cloned());
            s.tab = GameTab::Home;
            s.restore_detail_workspace();
            assert_eq!(s.tab, GameTab::Addon);
            assert_eq!(s.details_runtime.workspace.addon.as_deref(), Some("anr"));
            assert_eq!(
                s.details_runtime.workspace.opened,
                vec![
                    Tab::Core(GameTab::Home),
                    Tab::Addon("anr".into()),
                    Tab::Addon("optiscaler".into())
                ]
            );
            s.details_runtime
                .workspace
                .remove(&Tab::Addon("optiscaler".into()));
            s.select_home_section(HomeSection::Options, cx);
            s.details_runtime.settings.options_category = OptionsCategory::Advanced;
            s.save_detail_workspace(cx);
        });
        let saved_again = fresh
            .preferences()
            .unwrap()
            .details_workspaces
            .values()
            .next()
            .unwrap()
            .clone();
        assert_eq!(saved_again.opened, vec!["home", "addon:anr"]);
        assert_eq!(saved_again.selected, "advanced");

        restored.update(cx, |s, _| {
            s.details_runtime = super::super::State::for_game(s.games.first().cloned());
            s.tab = GameTab::Home;
            s.restore_detail_workspace();
            assert_eq!(s.tab, GameTab::Home);
            assert_eq!(s.details_runtime.home_section, HomeSection::Options);
            assert_eq!(
                s.details_runtime.settings.options_category,
                OptionsCategory::Advanced
            );
            assert_eq!(
                s.details_runtime.workspace.opened,
                vec![Tab::Core(GameTab::Home), Tab::Addon("anr".into())]
            );
        });
        std::fs::remove_dir_all(root).unwrap();
    }
    #[gpui::test]
    fn details_home_opens_unique_tabs_and_close_returns_home(cx: &mut TestAppContext) {
        let (root, host) = super::super::tests::fixture("workspace");
        let mut snapshot = host.addon_overview().unwrap();
        install_test_detail_addons(&mut snapshot);
        let (view, cx) =
            cx.add_window_view(|w, cx| Shell::new(host.clone(), root.join("home"), w, cx));
        view.update(cx, |s, cx| {
            s.preferences.reduce_motion = true;
            s.library_runtime.loaded = true;
            s.hub.overview = Some(snapshot);
            cx.notify();
        });
        cx.update(|w, _| w.activate_window());
        cx.simulate_resize(size(px(1280.), px(1000.)));
        cx.run_until_parked();
        let target = cx.debug_bounds("library-cover-0").unwrap();
        cx.simulate_click(target.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("details-home").is_some());
        let strip = cx.debug_bounds("game-details-tabs").unwrap();
        let addons_btn = cx.debug_bounds("details-home-Addons").unwrap();
        let overview_btn = cx.debug_bounds("details-home-Overview").unwrap();
        let options_btn = cx.debug_bounds("details-home-Options").unwrap();
        let reset_btn = cx.debug_bounds("details-home-Reset").unwrap();
        assert!(cx.debug_bounds("details-home-Advanced").is_none());
        assert!(addons_btn.right() <= overview_btn.left() + px(1.));
        assert!(overview_btn.right() <= options_btn.left() + px(1.));
        assert!(options_btn.right() <= reset_btn.left() + px(1.));
        assert!(
            f32::from(overview_btn.top() - strip.bottom()) <= 16.,
            "Home icons should sit close to the tab divider"
        );
        // Clicking Options stays inside Home without creating a top-rail tab.
        cx.simulate_click(options_btn.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("details-home").is_some());
        assert!(cx.debug_bounds("options-sidebar").is_some());
        assert!(cx.debug_bounds("game-tab-Options").is_none());
        cx.update(|_, cx| assert_eq!(view.read(cx).details_runtime.workspace.opened.len(), 1));

        // Return to Add-ons inside Home, then open/deduplicate/close an add-on top-rail tab.
        let addons_btn = cx.debug_bounds("details-home-Addons").unwrap();
        cx.simulate_click(addons_btn.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("game-addon-tab-optiscaler").is_none());
        for _ in 0..2 {
            let target = cx.debug_bounds("details-home-addon-optiscaler").unwrap();
            cx.simulate_click(target.center(), Modifiers::default());
            cx.run_until_parked();
            assert!(cx.debug_bounds("game-addon-tab-optiscaler").is_some());
            let target = cx.debug_bounds("game-tab-Home").unwrap();
            cx.simulate_click(target.center(), Modifiers::default());
            cx.run_until_parked();
        }
        cx.update(|_, cx| assert_eq!(view.read(cx).details_runtime.workspace.opened.len(), 2));
        let target = cx.debug_bounds("game-addon-tab-optiscaler").unwrap();
        cx.simulate_click(target.center(), Modifiers::default());
        cx.run_until_parked();
        let target = cx
            .debug_bounds("close-detail-tab-Addon(\"optiscaler\")")
            .unwrap();
        cx.simulate_click(target.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("details-home").is_some());
        assert!(cx.debug_bounds("game-addon-tab-optiscaler").is_none());
        assert_eq!(
            host.library().unwrap().len(),
            1,
            "closing a tab never removes its game"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
