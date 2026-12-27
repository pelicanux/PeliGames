//! Mount native contributions through the generic host, retaining the per-game identity.
use super::*;
use crate::screens::addon_panel::{Event, Panel};
use peligames_addon_kit::{manifest::Capability, native_ui};
pub(crate) struct Mounted {
    key: String,
    pub(crate) panel: Entity<Panel>,
    _subscription: Subscription,
    _footer_subscription: Subscription,
}
impl Shell {
    pub(super) fn game_detail_addon(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(id) = self.details_runtime.workspace.addon.clone() else {
            return div().into_any_element();
        };
        let Some(game) = self.details_runtime.selected.clone() else {
            return div().into_any_element();
        };
        let Some(metadata) = self.details_runtime.metadata.as_ref() else {
            return div().into_any_element();
        };
        if metadata.copy.reserved() {
            return panel(cx)
                .child(self.i18n.section("native-chrome", "addon_reserved_copy"))
                .into_any_element();
        }
        let Some(manifest) = self
            .installed_detail_addons()
            .into_iter()
            .find(|m| m.id == id)
        else {
            return div().into_any_element();
        };
        let Some(contribution) = manifest
            .contributions
            .iter()
            .find(|c| c.target != peligames_addon_kit::manifest::Target::Settings)
        else {
            return div().into_any_element();
        };
        let executable = metadata
            .executable
            .as_deref()
            .or(game.executable.as_deref())
            .map(std::path::PathBuf::from);
        let mochi = id == "dlssnr-mochizuki";
        let target = if mochi {
            &peligames_addon_kit::manifest::Target::GameFrameGeneration
        } else {
            &contribution.target
        };
        let declares = |capability| manifest.capabilities.contains(&capability);
        let game_files = declares(Capability::GameFiles);
        let directory = game_files.then(|| resolve_addon_directory(
            target,
            metadata.directory.as_deref().or(game.directory.as_deref()),
            game.platform.as_deref(),
            executable.as_deref(),
        )).flatten();
        let running = self.library_execution.is_running(game.id());
        let optiscaler_recommended = mochi && self.details_runtime.analysis.as_ref().is_some_and(|analysis| {
            analysis.upscalers.iter().flatten().any(|name| ["DLSS", "FSR", "XeSS"].iter().any(|family| name.starts_with(family)))
        });
        let key = format!(
            "{}:{}:{}:{}:{}:{}:{}",
            game.id(),
            id,
            directory
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            metadata.prefix.as_deref().unwrap_or_default(),
            metadata.proton.as_deref().unwrap_or_default(),
            self.preferences.language,
            optiscaler_recommended,
        );
        if self
            .details_runtime
            .addon_panel
            .as_ref()
            .is_none_or(|p| p.key != key)
        {
            let context = native_ui::Context {
                language: self.preferences.language.clone(),
                directory,
                native_game: game.platform.as_deref() == Some("native"),
                running,
                overview: false,
                optiscaler_recommended,
                menu_shortcuts: Default::default(),
                graphics_devices: Default::default(),
                game_id: Some(game.id().to_owned()),
                game_name: Some(game.info.name.clone()),
                launcher: Some(game.info.launcher.clone()),
                app_id: game.external_id.clone(),
                prefix: metadata
                    .prefix
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(std::path::PathBuf::from),
                proton: metadata
                    .proton
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(std::path::PathBuf::from),
                executable,
                launch: declares(Capability::NativeLaunch).then(Default::default),
            };
            let initial_category = self
                .details_runtime
                .pending_addon_nav
                .take_if(|(target_id, _)| target_id == &id)
                .and_then(|(_, cat)| cat);
            let host = self.services.clone();
            let target = contribution.target.clone();
            let route = contribution.route.clone();
            let sources = self.library_sources.clone();
            let reduce_motion = self.preferences.reduce_motion;
            let view = cx.new(|cx| {
                let mut panel = Panel::new_game_with_category(
                    host,
                    id,
                    target,
                    route,
                    context,
                    (sources, game),
                    game_files,
                    initial_category,
                    cx,
                );
                panel.set_reduce_motion(reduce_motion);
                panel.set_host_back_navigation(true);
                panel
            });
            let subscription = cx.subscribe(&view, |s, panel, event, cx| {
                match event {
                    Event::Host(id) if id == "feature-report" && panel.read(cx).addon_id() == "mangohud" => {
                        s.details_runtime.report_requested = true;
                    }
                    Event::Host(id) if id == "pelirun" => s.show_pelirun_in_panel(&panel, id, cx),
                    Event::Host(id) if id == "manage-nr" => {
                        if let Some(m) = s
                            .installed_detail_addons()
                            .into_iter()
                            .find(|m| m.group.as_deref() == Some("dlssnr"))
                        {
                            s.select_detail_tab(super::workspace::Tab::Addon(m.id), cx);
                        } else {
                            let message = s.i18n.section("native-chrome", "addon_nr_missing");
                            s.record_notice("error", None, message, cx);
                        }
                    }
                    Event::ActionFailed(error) => {
                        let source = panel.read(cx).addon_id().to_owned();
                        s.push_notice("error", Some(&source), error.clone(), None, cx);
                    }
                    Event::Changed => {
                        if !s.details_runtime.addon_fullscreen {
                            s.details_runtime.settings.loaded_key = None;
                            if let Some(game) = s.details_runtime.selected.clone() {
                                s.load_game_details(&game, cx);
                            }
                        }
                    }
                    Event::SubpageChanged => {
                        s.details_runtime.scrollbar.scroll.set_offset(point(px(0.), px(0.)));
                    }
                    Event::Fullscreen(active) => {
                        s.details_runtime.addon_fullscreen = *active;
                        s.set_browsing(*active);
                        if *active {
                            s.details_runtime
                                .scrollbar
                                .scroll
                                .set_offset(point(px(0.), px(0.)));
                        }
                    }
                    _ => {}
                }
                cx.notify();
            });
            let footer_subscription = cx.observe(&view, |_, view, cx| {
                if view.read(cx).has_subpage_footer() {
                    cx.notify();
                }
            });
            self.details_runtime.addon_fullscreen = false;
            self.details_runtime.motion.browsing = None;
            self.details_runtime.addon_panel = Some(Mounted {
                key,
                panel: view,
                _subscription: subscription,
                _footer_subscription: footer_subscription,
            });
        }
        let reduce_motion = self.preferences.reduce_motion;
        let panel = self
            .details_runtime
            .addon_panel
            .as_ref()
            .unwrap()
            .panel
            .clone();
        if let Some((_, pending_cat)) = self
            .details_runtime
            .pending_addon_nav
            .take_if(|(target_id, _)| target_id == panel.read(cx).addon_id())
        {
            panel.update(cx, |p, cx| {
                if let Some(cat) = pending_cat {
                    p.select_category(cat, cx);
                }
                p.refresh_silent(cx);
            });
        }
        panel.update(cx, |p, cx| p.set_running(running, cx));
        if panel.read(cx).reduce_motion() != reduce_motion {
            panel.update(cx, |p, _| p.set_reduce_motion(reduce_motion));
        }
        panel.into_any_element()
    }

    /// Whether the details page is open on the game at this library position.
    pub(crate) fn showing_details_of(&self, index: usize) -> bool {
        matches!(self.route, Route::Game(_))
            && self.games.get(index).is_some_and(|target| {
                self.details_runtime.selected.as_ref().is_some_and(|shown| {
                    shown.id() == target.id() && shown.info.launcher == target.info.launcher
                })
            })
    }

    pub(crate) fn open_game_addon_tab(
        &mut self,
        index: usize,
        addon_id: String,
        category: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(target_game) = self.games.get(index).cloned() else {
            return;
        };
        let same_game = self.showing_details_of(index);
        if same_game {
            self.details_runtime.motion.closing = None;
            self.details_runtime
                .workspace
                .open(super::workspace::Tab::Addon(addon_id.clone()));
            self.tab = GameTab::Addon;
            self.details_runtime.workspace.addon = Some(addon_id.clone());
            self.details_runtime.addon_fullscreen = false;
            self.details_runtime.motion.browsing = None;
            if let Some(mounted) = self
                .details_runtime
                .addon_panel
                .as_ref()
                .filter(|m| m.panel.read(cx).addon_id() == addon_id)
            {
                let panel = mounted.panel.clone();
                panel.update(cx, |p, cx| {
                    if let Some(cat) = category {
                        p.select_category(cat, cx);
                    }
                    p.refresh_silent(cx);
                });
            } else {
                self.details_runtime.pending_addon_nav = Some((addon_id, category));
            }
        } else {
            let mut next_state = super::State::for_game(Some(target_game));
            next_state.background_route = Some(match self.route {
                Route::Game(_) => self.details_runtime.background_route.unwrap_or(Route::Library),
                route => route,
            });
            if matches!(self.route, Route::Game(_)) {
                if let Some(mounted) = self.details_runtime.addon_panel.as_ref() {
                    mounted.panel.update(cx, |panel, _| panel.suspend_refresh());
                }
                next_state.covered_details = self.details_runtime.covered_details.take()
                    .or_else(|| Some(Box::new(super::CoveredDetails {
                        route: self.route,
                        tab: self.tab,
                        state: std::mem::take(&mut self.details_runtime),
                    })));
            }
            self.details_runtime = next_state;
            self.restore_detail_workspace();
            self.details_runtime.workspace.open(super::workspace::Tab::Core(GameTab::Home));
            self.details_runtime.workspace.open(super::workspace::Tab::Addon(addon_id.clone()));
            self.details_runtime.workspace.addon = Some(addon_id.clone());
            self.details_runtime.pending_addon_nav = Some((addon_id, category));
            self.tab = GameTab::Addon;
            self.route = Route::Game(index);
        }
        self.details_runtime.dismiss_dropdown();
        self.details_runtime.settings.confirm_reset = None;
        self.details_runtime
            .scrollbar
            .scroll
            .set_offset(point(px(0.), px(0.)));
        cx.notify();
    }
}

pub(super) fn mochi_overview(
    host: &peligames_desktop::DesktopServices,
    sources: &peligames_desktop::library::Sources,
    game: &LibraryGame,
    route: &str,
    language: String,
    executable: Option<String>,
) -> Option<(String, String)> {
    let destination = host.addon_game_destination(sources, game).ok()?;
    let directory = destination.dlss_destination?.into();
    let executable = destination.executable.or(executable);
    let session = host.native_addon_session("dlssnr-mochizuki", peligames_addon_kit::manifest::Target::GameOverview, route).ok()?;
    let context = native_ui::Context {
        language, directory: Some(directory), game_id: Some(game.id().into()),
        executable: executable.map(Into::into), overview: true,
        ..Default::default()
    };
    let raw = host.native_addon_call(&session, "native.view", serde_json::json!({"context": context, "action": null})).ok()?;
    let view: native_ui::View = serde_json::from_value(raw).ok()?;
    native_ui::validate(&view).ok()?;
    view.categories.into_iter()
        .flat_map(|category| category.sections)
        .flat_map(|section| section.controls)
        .find_map(|control| match control {
            native_ui::Control::Text { label, text } => Some((label, text)),
            _ => None,
        })
}

fn resolve_addon_directory(
    target: &peligames_addon_kit::manifest::Target,
    root: Option<&str>,
    platform: Option<&str>,
    executable: Option<&std::path::Path>,
) -> Option<std::path::PathBuf> {
    let root_dir = root
        .filter(|path| !path.trim().is_empty())
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_dir());
    let exe_dir = executable
        .and_then(|path| path.parent())
        .filter(|path| path.is_absolute() && path.is_dir())
        .map(|path| path.to_path_buf());
    match target {
        peligames_addon_kit::manifest::Target::GameMods
        | peligames_addon_kit::manifest::Target::GameMonitoring
        | peligames_addon_kit::manifest::Target::GameCaptures => root_dir.or(exe_dir),
        _ if platform == Some("native") => exe_dir.or(root_dir),
        _ => exe_dir,
    }
}

#[cfg(test)]
mod tests {
    use super::resolve_addon_directory;
    use peligames_addon_kit::manifest::Target;
    use std::fs;

    #[test]
    fn game_mods_prefers_game_root_even_when_native_executable_is_missing_or_nested() {
        let base = std::env::temp_dir().join(format!(
            "peligames-addon-dir-{}",
            std::process::id()
        ));
        let nested = base.join("Pal/Binaries/Win64");
        fs::create_dir_all(&nested).unwrap();
        let exe = nested.join("Game.exe");
        fs::write(&exe, b"").unwrap();

        // Native Linux game without executable (e.g. Steam native Valheim): resolves root directory.
        assert_eq!(
            resolve_addon_directory(
                &Target::GameMods,
                Some(base.to_str().unwrap()),
                Some("native"),
                None,
            ),
            Some(base.clone())
        );

        // Nested Unreal executable: GameMods uses game root, while FrameGeneration uses exe dir.
        assert_eq!(
            resolve_addon_directory(
                &Target::GameMods,
                Some(base.to_str().unwrap()),
                Some("proton"),
                Some(&exe),
            ),
            Some(base.clone())
        );
        assert_eq!(
            resolve_addon_directory(
                &Target::GameFrameGeneration,
                Some(base.to_str().unwrap()),
                Some("proton"),
                Some(&exe),
            ),
            Some(nested.clone())
        );

        // Captures only identify the game: no executable is required.
        assert_eq!(
            resolve_addon_directory(
                &Target::GameCaptures,
                Some(base.to_str().unwrap()),
                Some("proton"),
                None,
            ),
            Some(base.clone())
        );

        let _ = fs::remove_dir_all(&base);
    }
}
