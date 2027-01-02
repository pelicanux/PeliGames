//! Dispatch real GPUI mouse events against the native sidebar, with a private fixture.
use crate::{
    navigation::{NavDestination, Route, SettingsPage},
    screens::installation::Action,
    state::Shell,
};
use gpui::{Focusable, Modifiers, MouseButton, TestAppContext, point, px, size};
#[gpui::test]
fn sidebar_mouse_hover_and_tooltip_paint_do_not_panic(cx: &mut TestAppContext) {
    let root =
        std::env::temp_dir().join(format!("peligames-sidebar-ui-test-{}", std::process::id()));
    struct Fixture(std::path::PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let fixture = Fixture(root.clone());
    let services = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
    let (view, cx) =
        cx.add_window_view(|window, cx| Shell::new(services, root.join("home"), window, cx));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let target = NavDestination::Page(Route::Library);
    let key = format!("{target:?}");
    let center = cx.update(|_, cx| {
        view.read(cx).hints.anchors.borrow()[&key]
            .bounds
            .get()
            .center()
    });
    let before_hover = cx.update(|_, cx| view.read(cx).hints.anchors.borrow()[&key].bounds.get());
    cx.simulate_mouse_move(center, None, Modifiers::default());
    cx.update(|_, cx| assert_eq!(view.read(cx).nav_hover, Some(target)));
    // Exercise the overlay prepaint/paint without waiting on wall-clock timers.
    view.update(cx, |shell, cx| {
        shell.hints.visibility.close();
        shell.hints.visibility.enter(&key, true);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert_eq!(
            view.read(cx).hints.anchors.borrow()[&key].bounds.get(),
            before_hover,
            "hover must not resize or move the navigation hitbox"
        )
    });
    cx.simulate_mouse_move(point(px(700.), px(400.)), None, Modifiers::default());
    cx.update(|_, cx| assert!(!view.read(cx).hints.visibility.visible));
    // The toolbar keeps one row and uses the original compact-action breakpoint.
    for width in [1600., 1200., 960., 900.] {
        cx.simulate_resize(size(px(width), px(1200.)));
        cx.run_until_parked();
        cx.update(|_, cx| {
            let shell = view.read(cx);
            let anchors = shell.hints.anchors.borrow();
            let controls = [
                "library-filter",
                "locate-library",
                "rescan-library",
                "library-appearance",
                "library-social",
            ];
            let first = anchors[controls[0]].bounds.get();
            if width == 960. {
                assert!(
                    shell.library_search_width.get() >= 150.,
                    "search collapsed at minimum width: {}px",
                    shell.library_search_width.get()
                );
            }
            for key in controls {
                let bounds = anchors[key].bounds.get();
                assert!(
                    (f32::from(bounds.top() - first.top())).abs() < 1.,
                    "toolbar wrapped at {width}: {key}"
                );
                assert!(bounds.right() <= px(width), "toolbar overflow: {key}");
            }
        });
        let filter = cx.update(|_, cx| {
            view.read(cx).hints.anchors.borrow()["library-filter"]
                .bounds
                .get()
                .center()
        });
        cx.simulate_click(filter, Modifiers::default());
        cx.update(|_, cx| {
            assert!(
                view.read(cx).library_popup
                    == Some(crate::screens::library_toolbar::Popup::Filters)
            )
        });
        cx.simulate_keystrokes("escape");
        cx.update(|_, cx| assert!(view.read(cx).library_popup.is_none()));
    }
    cx.simulate_keystrokes("ctrl-k");
    cx.update(|window, cx| assert!(view.read(cx).query.focus_handle(cx).is_focused(window)));
    cx.simulate_input("Valheim");
    cx.update(|_, cx| assert_eq!(view.read(cx).query.read(cx).content.as_ref(), "Valheim"));
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| assert!(view.read(cx).query.read(cx).content.is_empty()));
    // Sweep the pinned dock items at both automatic-mode breakpoints.
    for width in [1200., 900.] {
        cx.simulate_resize(size(px(width), px(1200.)));
        for route in [Route::Library, Route::Settings] {
            view.update(cx, |shell, cx| {
                shell.preferences.reduce_motion = true;
                shell.preferences.sidebar_collapsed = None;
                shell.navigate(route, cx);
            });
            cx.run_until_parked();
            let destinations = cx.update(|_, cx| {
                let shell = view.read(cx);
                shell
                    .dock_entries()
                    .into_iter()
                    .filter_map(|entry| match entry {
                        peligames_desktop::dock::Entry::App(app) => {
                            Some(shell.dock_app_info(app).target)
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            });
            for destination in destinations {
                let key = format!("{destination:?}");
                let center = cx.update(|_, cx| {
                    view.read(cx).hints.anchors.borrow()[&key]
                        .bounds
                        .get()
                        .center()
                });
                cx.simulate_mouse_move(center, None, Modifiers::default());
                cx.update(|_, cx| {
                    assert_eq!(
                        view.read(cx).nav_hover,
                        Some(destination),
                        "hover: {destination:?}, width {width}"
                    )
                });
                // Keyboard focus uses the same destination and shows the help immediately.
                view.update(cx, |shell, cx| {
                    shell.keyboard_navigation = true;
                    shell.hints.close();
                    cx.notify();
                });
                cx.update(|window, cx| window.focus(&view.read(cx).nav_focus[&destination]));
                cx.run_until_parked();
                cx.update(|_, cx| assert!(view.read(cx).hints.visibility.visible));
                cx.update(|window, _| window.blur());
                cx.run_until_parked();
                cx.update(|_, cx| assert!(!view.read(cx).hints.visibility.visible));
                cx.simulate_mouse_move(point(px(700.), px(400.)), None, Modifiers::default());
            }
        }
    }
    // Settings categories outside the dock open from its application grid.
    let launcher = cx.update(|_, cx| {
        view.read(cx).hints.anchors.borrow()["dock-launcher"]
            .bounds
            .get()
            .center()
    });
    cx.simulate_click(launcher, Modifiers::default());
    cx.run_until_parked();
    let storage = cx.debug_bounds("dock-app-Storage").unwrap();
    cx.simulate_click(storage.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| {
        let shell = view.read(cx);
        assert_eq!(shell.route, Route::Settings);
        assert_eq!(shell.settings_page, SettingsPage::Storage);
    });
    // Verify real keyboard dispatch, not only direct typed navigation.
    let keyboard_target = NavDestination::Settings(SettingsPage::Tools);
    view.update(cx, |shell, cx| {
        shell.keyboard_navigation = true;
        cx.notify();
    });
    cx.update(|window, cx| window.focus(&view.read(cx).nav_focus[&keyboard_target]));
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.update(|_, cx| assert_eq!(view.read(cx).settings_page, SettingsPage::Tools));
    drop(fixture);
}

#[gpui::test]
fn the_form_opens_at_once_and_registers_nothing(cx: &mut TestAppContext) {
    let root = tempfile_entry_fixture();
    let services = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
    let (view, cx) =
        cx.add_window_view(|window, cx| Shell::new(services, root.join("home"), window, cx));
    cx.update(|window, _| window.activate_window());
    cx.simulate_resize(size(px(1280.), px(900.)));
    view.update(cx, |shell, cx| {
        shell.preferences.reduce_motion = true;
        shell.navigate(Route::Install, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("installation-panel").is_none(), "an empty form closes at once");
    view.update(cx, |shell, cx| shell.navigate(Route::Install, cx));
    cx.run_until_parked();
    cx.update(|_, cx| {
        let shell = view.read(cx);
        assert_eq!(shell.route, Route::Install);
        assert!(shell.services.library().unwrap().is_empty());
    });
    // Nothing answers before its turn.
    let folder = cx.debug_bounds("installation-default-folder").unwrap();
    cx.simulate_click(folder.center(), Modifiers::default());
    cx.update(|_, cx| assert!(!view.read(cx).installation_folder.is_chosen()));
    // A game that is ready would open if it were taken for an installer.
    let game = root.join("Some Game/game.exe");
    std::fs::create_dir_all(game.parent().unwrap()).unwrap();
    std::fs::write(&game, "MZ").unwrap();
    let install = cx.debug_bounds("installation-choose-install").unwrap();
    cx.simulate_click(install.center(), Modifiers::default());
    view.update(cx, |shell, cx| {
        let path = game.to_string_lossy().into_owned();
        shell.game_path.update(cx, |input, cx| input.set_content(path, cx));
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("installation-mismatch").is_some());
    let switch = cx.debug_bounds("installation-switch").unwrap();
    cx.simulate_click(switch.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("installation-mismatch").is_none());
    cx.update(|_, cx| {
        assert!(view.read(cx).installation_layout.action == Some(Action::Add));
    });
    cx.run_until_parked();
    let panel = cx.debug_bounds("installation-panel").unwrap();
    let summary = cx.debug_bounds("installation-summary").unwrap();
    let cover = cx.debug_bounds("installation-cover").unwrap();
    let config = cx.debug_bounds("installation-config").unwrap();
    assert!(
        summary.top() < config.top(),
        "cover starts alongside the game title"
    );
    assert!(
        (f32::from(cover.bottom() - config.bottom())).abs() <= 2.,
        "cover ends alongside the settings panel"
    );
    assert!(cover.size.width > px(0.) && cover.size.height > cover.size.width);
    assert!(config.right() <= panel.right());
    // CSS rem-based cover widths respond to interface scale; narrow space wraps.
    view.update(cx, |shell, cx| {
        shell.preferences.scale = 1.5;
        shell.preferences.sidebar_collapsed = Some(false);
        cx.notify();
    });
    cx.run_until_parked();
    let cover = cx.debug_bounds("installation-cover").unwrap();
    let config = cx.debug_bounds("installation-config").unwrap();
    assert!(cover.size.width > px(0.));
    assert!(config.top() > cover.top());
    cx.update(|_, cx| assert!(view.read(cx).services.library().unwrap().is_empty()));
    std::fs::remove_dir_all(root).unwrap();
}
fn tempfile_entry_fixture() -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "peligames-game-entry-ui-test-{}",
        std::process::id()
    ))
}

#[gpui::test]
fn installation_form_submits_to_the_real_registry(cx: &mut TestAppContext) {
    cx.update(crate::widgets::input::init);
    use std::os::unix::fs::PermissionsExt;
    let root =
        std::env::temp_dir().join(format!("peligames-submit-ui-test-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let executable = root.join("external.exe");
    std::fs::write(&executable, b"MZfixture").unwrap();
    let service = peligames_desktop::DesktopServices::open(root.join("config/PeliGames")).unwrap();
    let runner = service.runner_root().join("GE-fixture");
    std::fs::create_dir_all(&runner).unwrap();
    std::fs::write(runner.join("proton"), "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(
        runner.join("proton"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let scanned_runners = service.installation_runners(&root.join("home")).unwrap();
    let runner_idx = scanned_runners
        .iter()
        .position(|r| r.name == "GE-fixture")
        .expect("fixture proton runner should be discovered");
    let chosen_runner = scanned_runners[runner_idx].clone();
    let (view, cx) =
        cx.add_window_view(|window, cx| Shell::new(service, root.join("home"), window, cx));
    cx.update(|window, _| window.activate_window());
    cx.simulate_resize(size(px(1280.), px(900.)));
    view.update(cx, |shell, cx| {
        shell.preferences.reduce_motion = true;
        shell.route = Route::Install;
        shell.choose_installation(Action::Add, cx);
        shell.installation_runners = vec![chosen_runner];
        shell
            .game_name
            .update(cx, |i, cx| i.set_content("Fixture UI".into(), cx));
        shell.game_path.update(cx, |i, cx| {
            i.set_content(executable.to_string_lossy().into_owned(), cx)
        });
        shell.game_directory.update(cx, |i, cx| {
            i.set_content(root.join("prefix").to_string_lossy().into_owned(), cx)
        });
        assert!(!shell.installation_ready(cx));
        cx.notify();
    });
    cx.run_until_parked();
    let proton_trigger = cx.debug_bounds("installation-proton").unwrap();
    cx.simulate_click(proton_trigger.center(), Modifiers::default());
    cx.run_until_parked();
    let list = cx.debug_bounds("installation-runners-list").unwrap();
    assert!(list.bottom() <= proton_trigger.top() && list.top() >= px(0.), "it opens upwards");
    let runner_row = cx.debug_bounds("installation-runner-0").unwrap();
    cx.simulate_click(runner_row.center(), Modifiers::default());
    cx.run_until_parked();
    view.update(cx, |shell, cx| {
        assert!(!shell.installation_proton_open);
        assert_eq!(shell.installation_proton, runner.to_string_lossy());
        assert!(shell.installation_ready(cx));
    });
    // The entire name field, including its padding, must accept a real mouse click.
    cx.update(|window, cx| window.focus(&view.read(cx).query.focus_handle(cx)));
    let name_field = cx.debug_bounds("installation-name-field").unwrap();
    cx.simulate_click(
        name_field.origin + point(px(3.), px(3.)),
        Modifiers::default(),
    );
    cx.update(|window, cx| assert!(view.read(cx).game_name.focus_handle(cx).is_focused(window)));
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Name entered with mouse");
    cx.update(|_, cx| {
        assert_eq!(
            view.read(cx).game_name.read(cx).content.as_ref(),
            "Name entered with mouse"
        )
    });
    let menu = cx.debug_bounds("shortcut_menu").unwrap();
    cx.simulate_click(menu.center(), Modifiers::default());
    let submit = cx.debug_bounds("installation-submit").unwrap();
    cx.simulate_click(submit.center(), Modifiers::default());
    cx.run_until_parked();
    let shortcuts = |folder: &str| std::fs::read_dir(root.join("home").join(folder)).map_or(0, Iterator::count);
    assert_eq!((shortcuts(".local/share/applications"), shortcuts("Desktop")), (1, 0));
    cx.update(|_, cx| {
        let shell = view.read(cx);
        assert!(shell.message.is_none(), "{:?}", shell.message);
        assert_eq!(shell.route, Route::Library);
        assert_eq!(shell.games.len(), 1);
        assert!(shell.games[0].id().starts_with("peligames:"));
        assert!(shell.game_name.read(cx).content.is_empty());
    });
    assert!(root.join("prefix/installation.json").is_file());
    assert!(!root.join("prefix/drive_c").exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn interface_categories_preserve_the_original_tabs_and_fit_the_window(cx: &mut TestAppContext) {
    use crate::screens::interface::InterfaceTab;
    let root = std::env::temp_dir().join(format!(
        "peligames-interface-ui-test-{}",
        std::process::id()
    ));
    let services = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
    let (view, cx) =
        cx.add_window_view(|window, cx| Shell::new(services, root.join("home"), window, cx));
    cx.update(|window, _| window.activate_window());
    view.update(cx, |s, cx| {
        s.preferences.reduce_motion = true;
        s.route = Route::Settings;
        s.settings_page = SettingsPage::Interface;
        cx.notify();
    });
    for width in [1600., 960.] {
        cx.simulate_resize(size(px(width), px(1000.)));
        cx.run_until_parked();
        for key in ["standard", "hackerman", "neon-wave"] {
            let selector = match key {
                "standard" => "interface-theme-standard",
                "hackerman" => "interface-theme-hackerman",
                _ => "interface-theme-neon-wave",
            };
            let bounds = cx.debug_bounds(selector).unwrap();
            assert!(
                bounds.right() <= px(width - 24.),
                "theme overflow at {width}: {bounds:?}"
            );
        }
        let appearance = cx.debug_bounds("interface-tab-appearance").unwrap();
        cx.simulate_click(appearance.center(), Modifiers::default());
        cx.update(|_, cx| assert!(view.read(cx).interface_tab == InterfaceTab::Appearance));
        assert!(cx.debug_bounds("interface-appearance").is_some());
        cx.update(|window, cx| window.focus(&view.read(cx).interface_focus[1]));
        cx.simulate_keystrokes("right");
        cx.run_until_parked();
        cx.update(|window, cx| {
            let shell = view.read(cx);
            assert!(shell.interface_tab == InterfaceTab::Effects);
            assert!(shell.interface_focus[2].is_focused(window));
        });
        assert!(cx.debug_bounds("interface-effects").is_some());
        let themes = cx.debug_bounds("interface-tab-themes").unwrap();
        cx.simulate_click(themes.center(), Modifiers::default());
        cx.run_until_parked();
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn proton_cards_resize_and_steam_scan_requires_confirmation(cx: &mut TestAppContext) {
    use peligames_desktop::proton::{Family, RunnerRelease};
    let root =
        std::env::temp_dir().join(format!("peligames-proton-ui-test-{}", std::process::id()));
    let services = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
    let (view, cx) = cx
        .add_window_view(|window, cx| Shell::new(services.clone(), root.join("home"), window, cx));
    cx.update(|window, _| window.activate_window());
    let base = services.runner_root().join("ge-proton");
    std::fs::create_dir_all(base.join("new-version")).unwrap();
    std::fs::create_dir_all(base.join("old-version")).unwrap();
    std::fs::write(base.join("new-version/proton"), "fixture").unwrap();
    std::fs::write(base.join("old-version/proton"), "preserve").unwrap();
    std::fs::write(
        base.join("current.json"),
        r#"{"version":"new-version","directory":"new-version"}"#,
    )
    .unwrap();
    view.update(cx,|s,cx|{
        s.preferences.reduce_motion=true;s.route=Route::Settings;s.settings_page=SettingsPage::Protons;
        let release:RunnerRelease=serde_json::from_value(serde_json::json!({"family":"ge-proton","latest":"next-version","current":"new-version","installed_path":base.join("new-version"),"needs_update":true,"release_url":"https://example.invalid","asset":{"name":"fixture.tar.gz","browser_download_url":"https://example.invalid","size":1024,"digest":null},"checksum":null})).unwrap();
        s.protons.update(cx,|manager,cx|{manager.loaded=true;manager.cards[0].release=Some(release);cx.notify();});cx.notify();
    });
    for width in [1600., 960.] {
        cx.simulate_resize(size(px(width), px(1400.)));
        cx.run_until_parked();
        for f in Family::ALL {
            let bounds = cx
                .debug_bounds(match f {
                    Family::GeProton => "proton-card-ge-proton",
                    Family::CachyosProton => "proton-card-cachyos-proton",
                    Family::CachyosWineland => "proton-card-cachyos-wineland",
                    Family::WineStaging => "proton-card-wine-staging",
                    Family::WineProton => "proton-card-wine-proton",
                })
                .unwrap();
            assert!(
                bounds.right() <= px(width - 24.),
                "card overflow at {width}: {bounds:?}"
            );
        }
    }
    let toggle = |cx: &mut gpui::VisualTestContext| {
        view.update(cx, |s, cx| {
            let scan = s.preferences.scan_steam_protons;
            s.protons
                .update(cx, |manager, cx| manager.toggle_steam_runners(scan, cx));
        });
    };
    toggle(cx);
    cx.run_until_parked();
    assert!(!services.preferences().unwrap().scan_steam_protons);
    let frame = cx.debug_bounds("proton-confirmation").unwrap();
    let header = cx.debug_bounds("proton-confirmation-header").unwrap();
    let body = cx.debug_bounds("proton-confirmation-body").unwrap();
    let material = cx.update(|_, cx| view.read(cx).protons.read(cx).material.painted_bounds());
    assert!(
        (f32::from(material.left() - frame.left())).abs() <= 1.,
        "material shifted horizontally: {material:?} vs {frame:?}"
    );
    assert!(
        (f32::from(material.top() - frame.top())).abs() <= 1.,
        "material shifted vertically: {material:?} vs {frame:?}"
    );
    assert!(
        (f32::from(material.bottom() - frame.bottom())).abs() <= 1.,
        "material extends below frame"
    );
    assert!(
        header.top() >= frame.top() && header.bottom() <= body.top(),
        "header and body overlap"
    );
    assert!(body.bottom() <= frame.bottom());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).protons.read(cx).confirmation.is_none()));
    toggle(cx);
    cx.run_until_parked();
    let accept = cx.debug_bounds("proton-confirmation-accept").unwrap();
    cx.simulate_click(accept.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(services.preferences().unwrap().scan_steam_protons);
    toggle(cx);
    assert!(!services.preferences().unwrap().scan_steam_protons);
    view.update(cx, |s, cx| {
        s.protons.update(cx, |manager, cx| {
            manager.confirmation = Some(crate::screens::protons::Confirmation::Remove {
                family: Family::GeProton,
                version: "new-version".into(),
            });
            cx.notify();
        });
    });
    cx.run_until_parked();
    let accept = cx.debug_bounds("proton-confirmation-accept").unwrap();
    cx.simulate_click(accept.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(!base.join("new-version").exists());
    assert!(base.join("old-version/proton").is_file());
    cx.update(|_, cx| {
        let protons = view.read(cx).protons.read(cx);
        assert!(protons.confirmation.is_none());
        assert!(
            protons.cards[0]
                .release
                .as_ref()
                .unwrap()
                .current
                .is_none()
        );
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn interface_preferences_apply_immediately_and_survive_reopening(cx: &mut TestAppContext) {
    use crate::screens::interface::InterfaceTab;
    use crate::widgets::theme::palette;
    use peligames_desktop::interface::{Accent, Appearance, InterfaceTheme, LaunchEffect};
    let root = std::env::temp_dir().join(format!(
        "peligames-interface-backend-ui-{}",
        std::process::id()
    ));
    let service = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
    let (view, cx) =
        cx.add_window_view(|window, cx| Shell::new(service.clone(), root.join("home"), window, cx));
    cx.update(|window, _| window.activate_window());
    cx.simulate_resize(size(px(1600.), px(1800.)));
    view.update(cx, |s, cx| {
        s.route = Route::Settings;
        s.settings_page = SettingsPage::Interface;
        s.interface_tab = InterfaceTab::Appearance;
        s.preferences.reduce_motion = true;
        cx.notify();
    });
    cx.run_until_parked();
    let light = cx.debug_bounds("interface-mode-light").unwrap();
    cx.simulate_click(light.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        service.preferences().unwrap().interface.appearance,
        Appearance::Light
    );
    cx.update(|_, cx| {
        assert!(palette(cx).light);
        assert_eq!(palette(cx).text, 0x141724);
    });
    let green = cx.debug_bounds("interface-accent-green").unwrap();
    cx.simulate_click(green.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        service.preferences().unwrap().interface.accent,
        Accent::Green
    );
    let dark = cx.debug_bounds("interface-mode-dark").unwrap();
    cx.simulate_click(dark.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|window, cx| {
        assert_eq!(palette(cx).accent, Accent::Green.color());
        window.focus(view.read(cx).interface_runtime.sliders.glass_focus());
    });
    cx.simulate_keystrokes("end");
    cx.run_until_parked();
    assert_eq!(service.preferences().unwrap().interface.windows, 100);
    cx.update(|_, cx| assert!(palette(cx).opaque));
    view.update(cx, |s, cx| {
        s.interface_tab = InterfaceTab::Effects;
        cx.notify();
    });
    cx.run_until_parked();
    let disabled = cx.debug_bounds("interface-effect-disabled").unwrap();
    cx.simulate_click(disabled.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        service.preferences().unwrap().interface.launch_effect,
        LaunchEffect::Disabled
    );
    view.update(cx, |s, cx| {
        s.interface_tab = InterfaceTab::Themes;
        cx.notify();
    });
    cx.run_until_parked();
    let premium = cx.debug_bounds("interface-theme-hackerman").unwrap();
    cx.simulate_click(premium.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        service.preferences().unwrap().interface.theme,
        InterfaceTheme::Standard
    );
    let restored = service.preferences().unwrap();
    assert_eq!(restored.interface.accent, Accent::Green);
    assert_eq!(restored.interface.appearance, Appearance::Dark);
    assert_eq!(restored.interface.launch_effect, LaunchEffect::Disabled);
    view.update(cx, |s, cx| {
        s.interface_runtime
            .port
            .update(cx, |i, cx| i.set_content("0".into(), cx));
        s.save_rgb_port(cx);
        assert!(s.interface_runtime.error.is_some());
    });
    assert_eq!(service.preferences().unwrap().interface.openrgb.port, 6742);
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn svg_icons_keep_an_explicit_paint_color_in_both_appearances(cx: &mut TestAppContext) {
    use crate::widgets::{
        icons::{icon, icon_colored},
        theme::{Palette, Theme},
    };
    use gpui::{Hsla, Styled, rgb};
    use peligames_desktop::interface::{Appearance, Preferences};
    cx.update(|cx| {
        for appearance in [Appearance::Dark, Appearance::Light] {
            let preferences = Preferences {
                appearance,
                ..Default::default()
            };
            let colors = Palette::from_preferences(&preferences, None);
            cx.set_global(Theme(colors));
            // Svg::paint skips the entire drawing when its own style.text.color is None;
            // the containing Div's text color cannot satisfy that renderer contract.
            for name in [
                "search",
                "folder",
                "settings",
                "runner-download",
                "interface-image",
            ] {
                let mut drawing = icon(cx, name);
                assert_eq!(
                    drawing.style().text.as_ref().and_then(|t| t.color),
                    Some(Hsla::from(rgb(colors.text))),
                    "{name} must paint in {appearance:?}"
                );
            }
            // Colored sidebar/entry tiles keep a white glyph even in light appearance.
            let mut white_glyph = icon_colored("library", rgb(0xffffff));
            assert_eq!(
                white_glyph.style().text.as_ref().and_then(|t| t.color),
                Some(Hsla::from(rgb(0xffffff)))
            );
        }
    });
}

#[gpui::test]
fn maintenance_review_requires_acceptance_and_cancel_never_changes_profile(
    cx: &mut TestAppContext,
) {
    let root =
        std::env::temp_dir().join(format!("peligames-maintenance-ui-{}", std::process::id()));
    let config = root.join(".config/PeliGames");
    let host = peligames_desktop::DesktopServices::open(config.clone()).unwrap();
    std::fs::write(config.join("keep.txt"), "untouched").unwrap();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host.clone(), root.clone(), w, cx));
    cx.update(|w, _| w.activate_window());
    view.update(cx, |s, cx| {
        s.route = Route::Settings;
        s.settings_page = SettingsPage::Tools;
        s.preferences.reduce_motion = true;
        cx.notify();
    });
    cx.simulate_resize(size(px(1100.), px(1000.)));
    cx.run_until_parked();
    let channel = cx.debug_bounds("maintenance-channel").unwrap();
    cx.simulate_click(channel.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(host.experimental_updates());
    cx.update(|_, cx| assert_eq!(view.read(cx).maintenance.channel, Some(true)));
    let open = cx.debug_bounds("maintenance-reset").unwrap();
    cx.simulate_click(open.center(), Modifiers::default());
    cx.run_until_parked();
    let dialog = cx.debug_bounds("maintenance-confirmation").unwrap();
    assert!(dialog.right() <= px(1100.));
    assert!(dialog.bottom() <= px(1000.));
    let cancel = cx.debug_bounds("reset-cancel").unwrap();
    cx.simulate_click(cancel.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| assert!(!view.read(cx).maintenance.reset_open));
    assert_eq!(
        std::fs::read_to_string(config.join("keep.txt")).unwrap(),
        "untouched"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn library_grid_recents_and_list_keep_original_geometry_and_persist_favorites(
    cx: &mut TestAppContext,
) {
    use peligames_desktop::{GameInfo, library::LibraryGame};
    let root = std::env::temp_dir().join(format!("peligames-library-ui-{}", std::process::id()));
    let host =
        peligames_desktop::DesktopServices::open(root.join("home/.config/PeliGames")).unwrap();
    for (index, name) in ["A", "B", "C"].into_iter().enumerate() {
        host.add_library_entry(LibraryGame {
            minutes: 60,
            last_played: if index == 1 { 0 } else { index as u64 + 1 },
            ..LibraryGame::from_info(GameInfo {
                name: name.into(),
                path: format!("/fixture/game-{index}"),
                app_id: None,
                cover_url: None,
                launcher: "PeliGames".into(),
            })
        })
        .unwrap();
    }
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host.clone(), root.join("home"), w, cx));
    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        cx.notify();
    });
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1200.), px(1100.)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("recent-0").is_some());
    assert!(cx.debug_bounds("recent-1").is_none());
    assert!(cx.debug_bounds("recent-2").is_some());
    let toolbar = cx.debug_bounds("library-toolbar").unwrap();
    let title = cx.debug_bounds("library-section-first").unwrap();
    assert!((f32::from(title.top() - toolbar.bottom()) - 18.).abs() < 0.5);
    let cover = cx.debug_bounds("library-cover-0").unwrap();
    assert!((f32::from(cover.size.height) / f32::from(cover.size.width) - 1.5).abs() < 0.03);
    // A keyboard user sees the same actions as a pointer user. Enter on the
    // favorite must not bubble to the cover and open the game details.
    cx.update(|w, cx| {
        view.update(cx, |shell, cx| {
            shell.keyboard_navigation = true;
            w.focus(&shell.library_runtime.focus[&("PeliGames:/fixture/game-0".into(), false)].handle);
            cx.notify();
        });
    });
    cx.run_until_parked();
    let favorite = cx.debug_bounds("library-favorite-0").unwrap();
    assert_eq!(favorite.size, size(px(52.), px(52.)));
    let play_target = cx.debug_bounds("library-play-0").unwrap();
    assert_eq!(play_target.size, size(px(56.), px(56.)));
    let target_edge = point(favorite.center().x - px(20.), favorite.center().y);
    cx.simulate_click(target_edge, Modifiers::default());
    cx.run_until_parked();
    assert!(host.library().unwrap()[0].favorite);
    cx.simulate_keystrokes("tab");
    cx.simulate_keystrokes("enter");
    cx.simulate_event(gpui::KeyUpEvent { keystroke: gpui::Keystroke::parse("enter").unwrap() });
    cx.run_until_parked();
    assert!(!host.library().unwrap()[0].favorite);
    cx.update(|_, cx| assert_eq!(view.read(cx).route, Route::Library));
    let play = cx.debug_bounds("recent-play-0").unwrap();
    assert_eq!(play.size, size(px(40.), px(40.)));
    for scale in [0.8, 1., 1.5] {
        view.update(cx, |s, cx| {
            s.preferences.scale = scale;
            s.save_preferences(cx);
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let shell = view.read(cx);
            let input = shell.query.read(cx);
            assert_eq!(
                input.compact_font_family.as_ref(),
                crate::widgets::typography::BODY
            );
            assert_eq!(input.compact_font_size, 14. * scale);
            assert_eq!(input.compact_line_height, Some(21. * scale));
        });
        let cover = cx.debug_bounds("library-cover-0").unwrap();
        assert!((f32::from(cover.size.height) / f32::from(cover.size.width) - 1.5).abs() < 0.03);
    }
    view.update(cx, |s, cx| {
        s.preferences.scale = 1.;
        s.save_preferences(cx);
    });
    cx.run_until_parked();
    for (accent, appearance, reduce_motion) in [
        (
            peligames_desktop::interface::Accent::Orange,
            peligames_desktop::interface::Appearance::Dark,
            false,
        ),
        (
            peligames_desktop::interface::Accent::Blue,
            peligames_desktop::interface::Appearance::Dark,
            true,
        ),
        (
            peligames_desktop::interface::Accent::Blue,
            peligames_desktop::interface::Appearance::Light,
            false,
        ),
    ] {
        view.update(cx, |s, cx| {
            s.preferences.interface.accent = accent;
            s.preferences.interface.appearance = appearance;
            s.preferences.reduce_motion = reduce_motion;
            s.save_preferences(cx);
        });
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("library-section-first")
                .unwrap()
                .size
                .height
                >= px(27.)
        );
        assert!(cx.debug_bounds("library-section").unwrap().size.height >= px(27.));
    }
    view.update(cx, |s, cx| {
        s.preferences.interface.accent = peligames_desktop::interface::Accent::Blue;
        s.preferences.interface.appearance = peligames_desktop::interface::Appearance::Dark;
        s.preferences.reduce_motion = false;
        s.save_preferences(cx);
    });
    cx.run_until_parked();
    let grid_y = cx.debug_bounds("library-scroll").unwrap().top();
    let list = cx.update(|_, cx| {
        view.read(cx).hints.anchors.borrow()["library-list"]
            .bounds
            .get()
    });
    cx.simulate_click(list.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(host.preferences().unwrap().library_list);
    assert_eq!(cx.debug_bounds("library-scroll").unwrap().top(), grid_y);
    let row = cx.debug_bounds("library-cover-0").unwrap();
    assert!((f32::from(row.size.height) - 123.).abs() < 3.);
    cx.simulate_resize(size(px(960.), px(850.)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("library-cover-0").unwrap().right() <= px(960.));
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn library_scans_on_first_paint_without_a_manual_rescan(cx: &mut TestAppContext) {
    use peligames_desktop::{DesktopServices, installation::InstallationRequest, library::Sources};
    let root =
        std::env::temp_dir().join(format!("peligames-library-startup-{}", std::process::id()));
    let home = root.join("experiment/home");
    let source_home = root.join("source/home");
    let host = DesktopServices::open(home.join(".config/PeliGames")).unwrap();
    let source = DesktopServices::open(source_home.join(".config/PeliGames")).unwrap();
    let exe = root.join("Game.exe");
    std::fs::write(&exe, b"MZfixture").unwrap();
    let runner = root.join("GE-fixture");
    std::fs::create_dir_all(&runner).unwrap();
    std::fs::write(runner.join("proton"), b"#!/bin/sh\nexit 0\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(
        runner.join("proton"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    source
        .add_existing_game(InstallationRequest {
            name: "Discovered on startup".into(),
            directory: root.join("game-prefix").to_string_lossy().into_owned(),
            executable: exe.to_string_lossy().into_owned(),
            proton: runner.to_string_lossy().into_owned(),
            cover_url: None,
        })
        .unwrap();
    assert!(
        host.library().unwrap().is_empty(),
        "The experimental library starts without cached games"
    );
    let (view, cx) = cx.add_window_view(|w, cx| {
        let mut shell = Shell::new(host.clone(), home.clone(), w, cx);
        shell.library_sources = Sources {
            home: source_home.clone(),
            peligames_config: source.root().into(),
        };
        shell
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let shell = view.read(cx);
        assert!(shell.library_runtime.loaded);
        assert!(!shell.library_scanning);
        assert_eq!(shell.games.len(), 1);
        assert_eq!(shell.games[0].info.name, "Discovered on startup");
    });
    assert!(cx.debug_bounds("library-cover-0").is_some());
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn empty_library_keeps_original_actions_and_search_feedback(cx: &mut TestAppContext) {
    let root =
        std::env::temp_dir().join(format!("peligames-library-empty-ui-{}", std::process::id()));
    let host =
        peligames_desktop::DesktopServices::open(root.join("home/.config/PeliGames")).unwrap();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        cx.notify();
    });
    cx.simulate_resize(size(px(1200.), px(900.)));
    cx.run_until_parked();
    for selector in ["library-empty-action-0", "library-empty-action-1"] {
        assert_eq!(
            cx.debug_bounds(selector).unwrap().size,
            size(px(104.), px(104.))
        );
    }
    let old_action = cx.debug_bounds("library-empty-action-0").unwrap();
    view.update(cx, |s, cx| {
        s.query.update(cx, |q, cx| {
            q.content = "missing".into();
            cx.notify();
        });
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("library-no-results").is_some());
    // GPUI keeps debug selectors in its reusable frame map; verify that the
    // old action is no longer interactive rather than trusting stale bounds.
    cx.simulate_click(old_action.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(view.read(cx).route, Route::Library));
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn cover_context_menu_uses_original_order_closes_and_confirms_removal(cx: &mut TestAppContext) {
    use peligames_desktop::{GameInfo, library::LibraryGame};
    let root = std::env::temp_dir().join(format!("peligames-cover-menu-ui-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let executable = root.join("Game.exe");
    std::fs::write(&executable, b"fixture").unwrap();
    let host = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
    host.add_library_entry(LibraryGame {
        last_played: 1,
        ..LibraryGame::from_info(GameInfo {
            name: "Fixture".into(),
            path: executable.to_string_lossy().into_owned(),
            app_id: None,
            cover_url: None,
            launcher: "PeliGames".into(),
        })
    })
    .unwrap();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host.clone(), root.join("home"), w, cx));
    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        cx.notify();
    });
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1200.), px(1000.)));
    cx.run_until_parked();
    let cover = cx.debug_bounds("library-cover-0").unwrap();
    cx.simulate_mouse_down(cover.center(), MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(cover.center(), MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    let menu = cx.debug_bounds("library-cover-context").unwrap();
    assert!(
        menu.right() <= px(1192.) && menu.bottom() <= px(992.),
        "menu bounds: {menu:?}"
    );
    let mut previous = menu.top();
    for name in [
        "cover-menu-start",
        "cover-menu-favorite",
        "cover-menu-duplicate",
        "cover-menu-details",
        "cover-menu-logs",
        "cover-menu-configure",
        "cover-menu-change-cover",
        "cover-menu-reset-cover",
        "cover-menu-scan",
        "cover-menu-remove",
        "cover-menu-uninstall",
    ] {
        let bounds = cx.debug_bounds(name).unwrap();
        assert!(bounds.top() >= previous, "Menu item out of order: {name}");
        previous = bounds.top();
    }
    let favorite = cx.debug_bounds("cover-menu-favorite").unwrap();
    cx.simulate_click(favorite.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(host.library().unwrap()[0].favorite);
    cx.update(|_, cx| assert_eq!(view.read(cx).route, Route::Library));
    // Reopen on a recent banner: it has the same menu and Escape restores focus.
    let recent = cx.debug_bounds("recent-0").unwrap();
    cx.simulate_mouse_down(recent.center(), MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(recent.center(), MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.update(|w, cx| {
        let shell = view.read(cx);
        let game = &shell.games[0];
        let key = (format!("{}:{}", game.info.launcher, game.info.path), true);
        assert!(shell.library_runtime.focus[&key].handle.is_focused(w));
    });
    cx.update(|_, cx| assert_eq!(view.read(cx).route, Route::Library));
    cx.simulate_mouse_down(cover.center(), MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(cover.center(), MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    let remove = cx.debug_bounds("cover-menu-remove").unwrap();
    cx.simulate_click(remove.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(host.library().unwrap().len(), 1);
    let cancel = cx.debug_bounds("library-remove-cancel").unwrap();
    cx.simulate_click(cancel.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(host.library().unwrap().len(), 1);
    cx.simulate_mouse_down(cover.center(), MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(cover.center(), MouseButton::Right, Modifiers::default());
    cx.run_until_parked();
    let remove = cx.debug_bounds("cover-menu-remove").unwrap();
    cx.simulate_click(remove.center(), Modifiers::default());
    cx.run_until_parked();
    let confirm = cx.debug_bounds("library-remove-confirm").unwrap();
    cx.simulate_click(confirm.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(host.library().unwrap().is_empty());
    assert_eq!(std::fs::read(executable).unwrap(), b"fixture");
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn titlebar_preferences_credits_and_notification_flows(cx: &mut TestAppContext) {
    let root =
        std::env::temp_dir().join(format!("peligames-titlebar-ui-test-{}", std::process::id()));
    let services = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
    let saved = services.clone();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(services, root.join("home"), w, cx));
    // The notification panel slides on the real clock, away from where it is clicked.
    view.update(cx, |s, _| s.preferences.reduce_motion = true);
    cx.simulate_resize(size(px(1200.), px(1000.)));
    cx.update(|w, _| {
        w.activate_window();
        w.refresh();
    });
    cx.run_until_parked();
    let gear = cx.debug_bounds("quick-settings").unwrap();
    cx.simulate_click(gear.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|w, _| w.refresh());
    cx.run_until_parked();
    assert!(cx.debug_bounds("launcher-settings-menu").is_some());
    let old = cx.update(|_, cx| view.read(cx).preferences.scale);
    let target = cx.debug_bounds("quick-scale-minus").unwrap().center();
    cx.simulate_mouse_move(target, None, Modifiers::default());
    cx.simulate_click(target, Modifiers::default());
    cx.update(|w, _| w.refresh());
    cx.run_until_parked();
    assert!(
        (saved.preferences().unwrap().scale - (old - 0.1)).abs() < 0.001,
        "old={old}, saved={}, popup={:?}, target={target:?}",
        saved.preferences().unwrap().scale,
        cx.update(|_, cx| view.read(cx).chrome_ui.popup.map(|p| p as u8))
    );
    let target = cx.debug_bounds("quick-language").unwrap().center();
    cx.simulate_click(target, Modifiers::default());
    cx.update(|w, _| w.refresh());
    cx.run_until_parked();
    let target = cx.debug_bounds("language-en").unwrap().center();
    cx.simulate_click(target, Modifiers::default());
    cx.update(|w, _| w.refresh());
    cx.run_until_parked();
    assert_eq!(saved.preferences().unwrap().language, "en");
    cx.update(|_, cx| {
        assert!(
            view.read(cx).chrome_ui.popup.is_none(),
            "language selection did not close popup"
        )
    });
    cx.update(|w, _| w.refresh());
    cx.run_until_parked();
    // GPUI keeps debug bounds from previous frames; closure is verified by state and subsequent clicks.
    let target = cx.debug_bounds("credits").unwrap().center();
    cx.simulate_click(target, Modifiers::default());
    cx.update(|w, _| w.refresh());
    cx.run_until_parked();
    assert!(cx.debug_bounds("credits-content").is_some());
    let target = cx.debug_bounds("credits-licenses").unwrap().center();
    cx.simulate_click(target, Modifiers::default());
    cx.update(|w, _| w.refresh());
    cx.run_until_parked();
    // Parsing happens in a background task; modal close must remain responsive.
    cx.simulate_keystrokes("escape");
    cx.update(|w, _| w.refresh());
    cx.run_until_parked();
    assert!(cx.debug_bounds("credits-licenses").is_some());
    cx.simulate_keystrokes("escape");
    cx.update(|w, _| w.refresh());
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).chrome_ui.modal.is_none()));
    view.update(cx, |s, cx| {
        s.chrome_ui
            .store
            .reconcile("launcher", Some("99.0.0"), false);
        cx.notify();
    });
    cx.run_until_parked();
    let target = cx.debug_bounds("notifications").unwrap().center();
    cx.simulate_click(target, Modifiers::default());
    cx.update(|w, _| w.refresh());
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert!(
            s.chrome_ui.popup == Some(crate::screens::chrome::Popup::Bell),
            "bell did not open"
        );
        assert_eq!(s.chrome_ui.store.items.len(), 1);
        assert!(s.chrome_ui.store.items.iter().all(|n| !n.unread));
    });
    let target = cx.debug_bounds("notification-clear").unwrap().center();
    cx.simulate_click(target, Modifiers::default());
    cx.update(|w, _| w.refresh());
    cx.run_until_parked();
    let saved = peligames_desktop::notifications::Store::read(saved.root()).unwrap();
    assert!(saved.items.is_empty());
    assert!(saved.seen.contains(&"launcher:99.0.0".into()));
    cx.simulate_keystrokes("escape");
    cx.update(|w, _| w.refresh());
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).chrome_ui.popup.is_none()));
    view.update(cx, |s, cx| {
        s.launcher_updates.update(cx, |updater, cx| {
            updater.offer_for_test(peligames_desktop::launcher_updates::UpdateInfo {
                current: "0.5.5".into(),
                latest: Some("v99.0.0".into()),
                available: true,
                notes: "Fixture release".into(),
                packages: vec![],
                preferred: None,
                appimage: false,
                format: String::new(),
                experimental: false,
            });
            cx.notify();
        });
    });
    cx.run_until_parked();
    let target = cx.debug_bounds("update").unwrap().center();
    cx.simulate_click(target, Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(view.read(cx).chrome_ui.modal == Some(crate::screens::chrome::Modal::Update))
    });
    let target = cx.debug_bounds("credits").unwrap().center();
    cx.simulate_click(target, Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(view.read(cx).chrome_ui.modal == Some(crate::screens::chrome::Modal::Update))
    });
    cx.simulate_keystrokes("escape");
    cx.update(|w, _| w.refresh());
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).chrome_ui.modal.is_none()));
    let _ = std::fs::remove_dir_all(root);
}

#[gpui::test]
fn update_check_ring_turns_around_the_center_of_its_button(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!("peligames-ring-ui-test-{}", std::process::id()));
    struct Fixture(std::path::PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _fixture = Fixture(root.clone());
    let services = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
    let (view, cx) =
        cx.add_window_view(|window, cx| Shell::new(services, root.join("home"), window, cx));
    cx.run_until_parked();
    view.update(cx, |shell, cx| {
        shell
            .launcher_updates
            .update(cx, |updater, cx| updater.check(true, cx));
    });
    cx.run_until_parked();
    let button = cx.debug_bounds("update").unwrap();
    let ring = cx.debug_bounds("launcher-update-ring").unwrap();
    assert_eq!(ring.size, size(px(28.), px(28.)));
    assert_eq!(ring.center(), button.center());
}

#[gpui::test]
fn titlebar_repeated_clicks_preserve_pointer_capture_and_settings_accent(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!(
        "peligames-titlebar-events-test-{}",
        std::process::id()
    ));
    let services = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
    let app = cx.clone();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(services, root.join("home"), w, cx));
    cx.simulate_resize(size(px(1200.), px(1000.)));
    cx.update(|w, _| w.activate_window());
    cx.run_until_parked();
    for _ in 0..12 {
        let target = cx.debug_bounds("quick-settings").unwrap().center();
        cx.simulate_mouse_move(point(px(600.), px(22.)), None, Modifiers::default());
        cx.simulate_mouse_down(target, gpui::MouseButton::Left, Modifiers::default());
        // Hover changes and a redraw occur between press and release.
        cx.simulate_mouse_move(target, Some(gpui::MouseButton::Left), Modifiers::default());
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        cx.simulate_mouse_up(target, gpui::MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert!(view.read(cx).chrome_ui.popup == Some(crate::screens::chrome::Popup::Settings))
        });
        cx.simulate_click(target, Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| assert!(view.read(cx).chrome_ui.popup.is_none()));
    }
    for id in [
        "credits",
        "notifications",
        "quick-settings",
        "minimize",
        "maximize",
        "close",
    ] {
        let target = cx.debug_bounds(id).unwrap().center();
        cx.simulate_mouse_move(target, None, Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).chrome_hover, Some(id)));
    }
    let target = cx.debug_bounds("quick-settings").unwrap().center();
    cx.simulate_click(target, Modifiers::default());
    cx.run_until_parked();
    let target = cx.debug_bounds("quick-preferences").unwrap().center();
    cx.simulate_click(target, Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert_eq!(s.route, Route::Settings);
        assert_eq!(s.settings_page, SettingsPage::Tools);
        assert!(s.chrome_ui.popup.is_none());
        assert!(s.titlebar_settings_selected());
    });
    // Stay highlighted after the pointer leaves, then clear when leaving Preferences.
    cx.simulate_mouse_move(point(px(600.), px(400.)), None, Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).titlebar_settings_selected()));
    view.update(cx, |s, cx| s.navigate(Route::Library, cx));
    cx.run_until_parked();
    cx.update(|_, cx| assert!(!view.read(cx).titlebar_settings_selected()));
    let target = cx.debug_bounds("close").unwrap().center();
    cx.simulate_mouse_move(target, None, Modifiers::default());
    cx.simulate_click(target, Modifiers::default());
    cx.run_until_parked();
    app.update(|cx| assert!(cx.windows().is_empty()));
    let _ = std::fs::remove_dir_all(root);
}

#[gpui::test]
fn quick_settings_compact_list_occludes_scale_and_labels_fit(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!(
        "peligames-quick-settings-test-{}",
        std::process::id()
    ));
    let service = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
    let saved = service.clone();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(service, root.join("home"), w, cx));
    cx.simulate_resize(size(px(1200.), px(1000.)));
    cx.update(|w, _| w.activate_window());
    cx.run_until_parked();
    for scale in [0.9, 1., 1.5] {
        view.update(cx, |s, cx| {
            s.preferences.scale = scale;
            s.save_preferences(cx);
        });
        cx.run_until_parked();
        let target = cx.debug_bounds("quick-settings").unwrap().center();
        cx.simulate_click(target, Modifiers::default());
        cx.run_until_parked();
        for id in ["quick-language", "quick-effects"] {
            let label = cx
                .debug_bounds(if id == "quick-language" {
                    "quick-language-label"
                } else {
                    "quick-effects-label"
                })
                .unwrap();
            let trigger = cx.debug_bounds(id).unwrap();
            assert!(
                label.right() + px(9.) <= trigger.left(),
                "label overlaps trigger at {scale}"
            );
            assert!(trigger.right() <= px(1200.));
        }
        let target = cx.debug_bounds("quick-effects").unwrap().center();
        cx.simulate_click(target, Modifiers::default());
        cx.run_until_parked();
        let popup = cx.debug_bounds("submenu-quick-effects").unwrap();
        let trigger = cx.debug_bounds("quick-effects").unwrap();
        assert!(popup.size.width >= trigger.size.width);
        let target = cx.debug_bounds("effects-performance").unwrap().center();
        cx.simulate_click(target, Modifiers::default());
        cx.run_until_parked();
        assert!(saved.preferences().unwrap().reduce_motion);
        assert_eq!(
            saved.preferences().unwrap().scale,
            scale,
            "click went through the submenu into scale controls"
        );
        let target = cx.debug_bounds("quick-effects").unwrap().center();
        cx.simulate_click(target, Modifiers::default());
        cx.run_until_parked();
        cx.simulate_keystrokes("home enter");
        cx.run_until_parked();
        assert!(!saved.preferences().unwrap().reduce_motion);
        let target = cx.debug_bounds("quick-language").unwrap().center();
        cx.simulate_click(target, Modifiers::default());
        cx.run_until_parked();
        let menu = cx.debug_bounds("submenu-quick-language").unwrap();
        assert!(menu.left() >= px(8.) && menu.right() <= px(1192.));
        for id in ["language-auto", "language-pt-BR", "language-en"] {
            let row = cx.debug_bounds(id).unwrap();
            assert!(
                f32::from(row.size.height) <= (28_f32.max(12. * scale * 1.4 + 10.)) + 1.,
                "language wrapped at scale {scale}: {id}"
            );
        }
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|_, cx| assert!(view.read(cx).chrome_ui.popup.is_none()));
    }
    let _ = std::fs::remove_dir_all(root);
}

#[gpui::test]
fn addon_hub_is_integrated_and_filters_use_the_real_snapshot(cx: &mut TestAppContext) {
    let root =
        std::env::temp_dir().join(format!("peligames-hub-ui-fixture-{}", std::process::id()));
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(root.clone());
    let services = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
    let snapshot = services.addon_overview().unwrap();
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut s = Shell::new(services, root.join("home"), window, cx);
        // Resizing also slides the sidebar for 300 ms of real time. At 1000 px the bar of the store
        // has two rows until the sidebar has given it enough width, so a control could move between
        // reading its position and clicking on it.
        s.preferences.reduce_motion = true;
        s.hub.loaded = true;
        s.hub.overview = Some(snapshot);
        s.route = Route::AddonHub;
        s
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    for width in [1600., 1000., 760.] {
        cx.simulate_resize(size(px(width), px(1000.)));
        cx.run_until_parked();
        let page = cx.debug_bounds("addon-hub-page").unwrap();
        assert!(page.left() > px(0.));
        assert!(page.right() <= px(width));
        let card = cx.debug_bounds("hub-card-optiscaler").unwrap();
        assert!(card.right() <= page.right());
        let category = cx.debug_bounds("hub-categories").unwrap().center();
        cx.simulate_click(category, Modifiers::default());
        cx.run_until_parked();
        let menu = cx.debug_bounds("hub-category-menu").unwrap();
        assert!(menu.right() <= px(width));
        assert!(menu.left() >= px(0.));
        let frame_gen = cx
            .debug_bounds("hub-category-frame-generation")
            .unwrap()
            .center();
        cx.simulate_click(frame_gen, Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).hub.category,
                "frame-generation",
                "category click failed at {width}; menu {menu:?}; target {frame_gen:?}"
            )
        });
        assert!(cx.debug_bounds("hub-card-anr").is_some());
        view.update(cx, |s, cx| {
            s.hub.category = "mods".into();
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("hub-card-nexus").is_some());
        view.update(cx, |s, cx| {
            s.hub.category = "all".into();
            cx.notify();
        });
        cx.run_until_parked();
    }
    let category = cx.debug_bounds("hub-categories").unwrap().center();
    cx.simulate_click(category, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_keystrokes("end enter");
    cx.run_until_parked();
    cx.update(|w, cx| {
        let shell = view.read(cx);
        assert_eq!(shell.hub.category, "captures");
        assert!(shell.hub.focus["hub-categories"].is_focused(w));
    });
    view.update(cx, |s, cx| {
        s.hub.category = "all".into();
        cx.notify();
    });
    cx.run_until_parked();
    let help = cx.debug_bounds("hub-help").unwrap().center();
    cx.simulate_click(help, Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("hub-guide-open").is_some());
    view.update(cx, |s, cx| {
        s.hub.guide.hide();
        cx.notify();
    });
    cx.run_until_parked();
    let opti_card = cx.debug_bounds("hub-card-optiscaler").unwrap().center();
    cx.simulate_click(opti_card, Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("hub-addon-details").is_some());
    view.update(cx, |s, cx| {
        s.hub.scroll.set_offset(gpui::point(px(0.), px(-260.)));
        cx.notify();
    });
    cx.run_until_parked();
    let report_btn = cx.debug_bounds("hub-page-report").unwrap().center();
    cx.simulate_click(report_btn, Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("hub-report-dialog").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).hub.report.is_none()));
    view.update(cx, |s, cx| {
        s.hub.scroll.set_offset(gpui::point(px(0.), px(0.)));
        cx.notify();
    });
    cx.run_until_parked();
    let back_btn = cx.debug_bounds("hub-page-back").unwrap().center();
    cx.simulate_click(back_btn, Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).hub.details.selected.is_none()));
    view.update(cx, |s, cx| {
        s.hub
            .search
            .update(cx, |i, cx| i.set_content("not-a-real-addon".into(), cx));
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).hub_entries(cx).is_empty()));
    let library = cx.update(|_, cx| {
        view.read(cx).hints.anchors.borrow()[&format!("{:?}", NavDestination::Page(Route::Library))]
            .bounds
            .get()
            .center()
    });
    cx.simulate_click(library, Modifiers::default());
    cx.update(|_, cx| assert_eq!(view.read(cx).route, Route::Library));
}

#[gpui::test]
fn library_grid_fills_all_columns_at_default_window_size_without_empty_column(
    cx: &mut TestAppContext,
) {
    let root = std::env::temp_dir().join(format!(
        "peligames-grid-columns-ui-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let services = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
    for index in 0..8 {
        services
            .add_library_entry(peligames_desktop::library::LibraryGame::from_info(
                peligames_desktop::GameInfo {
                    name: format!("Grid Game {index}"),
                    path: format!("/fixture/grid-game-{index}"),
                    app_id: None,
                    cover_url: None,
                    launcher: "PeliGames".into(),
                },
            ))
            .unwrap();
    }
    let (view, cx) =
        cx.add_window_view(|window, cx| Shell::new(services, root.join("home"), window, cx));
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1200.), px(820.)));
    for (collapsed, expected_cols) in [(Some(true), 6usize), (Some(false), 5usize)] {
        view.update(cx, |shell, cx| {
            shell.preferences.sidebar_collapsed = collapsed;
            shell.preferences.reduce_motion = true;
            shell.sidebar_motion = Default::default();
            shell.library_runtime.loaded = true;
            cx.notify();
        });
        cx.run_until_parked();
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        const COVERS: &[&str] = &[
            "library-cover-0",
            "library-cover-1",
            "library-cover-2",
            "library-cover-3",
            "library-cover-4",
            "library-cover-5",
        ];
        let row_top = cx.debug_bounds(COVERS[0]).unwrap().top();
        for (col, selector) in COVERS.iter().enumerate().take(expected_cols).skip(1) {
            let bounds = cx
                .debug_bounds(selector)
                .unwrap_or_else(|| panic!("missing cover {col}"));
            assert_eq!(
                bounds.top(),
                row_top,
                "cover {col} wrapped onto second row for collapsed={collapsed:?}"
            );
        }
        let last_in_row = cx.debug_bounds(COVERS[expected_cols - 1]).unwrap();
        let collection = cx.debug_bounds("library-collection").unwrap();
        let right_slack = f32::from(collection.right() - last_in_row.right());
        assert!(
            right_slack < 30.,
            "unexpected empty space on right ({right_slack}px) for collapsed={collapsed:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn covers_settings_and_context_menu_reflect_steamgriddb_key_configuration(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!("peligames-covers-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let services =
        peligames_desktop::DesktopServices::open(root.join("home/.config/PeliGames")).unwrap();
    let (view, cx) = cx
        .add_window_view(|window, cx| Shell::new(services.clone(), root.join("home"), window, cx));
    cx.update(|w, _| w.activate_window());
    view.update(cx, |s, cx| {
        s.route = Route::Settings;
        s.settings_page = SettingsPage::Covers;
        s.preferences.reduce_motion = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("cover-api-section").is_some());
    assert!(cx.debug_bounds("covers-toggle-key").is_some());
    assert!(cx.debug_bounds("covers-remove-key").is_some());
    assert!(cx.debug_bounds("covers-get-key").is_some());
    view.update(cx, |s, cx| {
        assert!(!s.covers.configured);
        assert!(!s.covers.show);
        s.covers
            .key_input
            .update(cx, |input, cx| input.set_content("abc-secret".into(), cx));
    });
    cx.run_until_parked();
    view.update(cx, |s, cx| {
        assert!(s.covers.configured);
        assert_eq!(
            services.steamgriddb_api_key().unwrap().as_deref(),
            Some("abc-secret")
        );
        assert!(s.covers.key_input.read(cx).masked);
    });
    let toggle = cx.debug_bounds("covers-toggle-key").unwrap();
    cx.simulate_click(toggle.center(), Modifiers::default());
    cx.run_until_parked();
    view.update(cx, |s, cx| {
        assert!(s.covers.show);
        assert!(!s.covers.key_input.read(cx).masked);
    });
    let remove = cx.debug_bounds("covers-remove-key").unwrap();
    cx.simulate_click(remove.center(), Modifiers::default());
    cx.run_until_parked();
    view.update(cx, |s, cx| {
        assert!(!s.covers.configured);
        assert!(s.covers.key_input.read(cx).content.is_empty());
        assert!(services.steamgriddb_api_key().unwrap().is_none());
    });
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn game_logs_window_opens_switches_tabs_deletes_and_closes_on_escape(app: &mut TestAppContext) {
    use peligames_desktop::{GameInfo, library::LibraryGame};
    let root = std::env::temp_dir().join(format!("peligames-logs-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let config = root.join("home/.config/PeliGames");
    let services = peligames_desktop::DesktopServices::open(config.clone()).unwrap();
    let game = LibraryGame::from_info(GameInfo {
        name: "Logs Test".into(),
        path: root.join("logs-ui-game").to_string_lossy().into_owned(),
        app_id: None,
        cover_url: None,
        launcher: "PeliGames".into(),
    });
    services.add_library_entry(game.clone()).unwrap();
    let log_base = peligames_desktop::paths::layout::join(&config, "game-logs");
    let log_root = peligames_desktop::game_logs::prepare_root_at(
        &log_base,
        game.id(),
        &game.info.name,
        std::path::Path::new("/fixture/game.exe"),
        std::path::Path::new("/fixture/prefix"),
    )
    .unwrap();
    let current_dir = peligames_desktop::game_logs::rotate_at(&log_root).unwrap();
    std::fs::write(current_dir.join("execution.log"), "[INFO] current session").unwrap();
    std::fs::create_dir_all(log_root.join("previous")).unwrap();
    std::fs::write(
        log_root.join("previous/execution.log"),
        "[WARN] prior session",
    )
    .unwrap();

    let (view, cx) = app
        .add_window_view(|window, cx| Shell::new(services.clone(), root.join("home"), window, cx));
    cx.update(|w, _| w.activate_window());
    view.update(cx, |s, cx| {
        s.preferences.reduce_motion = true;
        s.library_runtime.loaded = true;
        cx.notify();
    });
    cx.run_until_parked();

    cx.update(|window, cx| {
        view.update(cx, |s, cx| s.open_game_logs(&game, window, cx));
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("game-logs-window").is_none());
    let handle = view.update(cx, |s, _| s.library_runtime.log_windows[&crate::screens::library::model::identity(&game)]);
    cx.update(|window, cx| view.update(cx, |s, cx| s.open_game_logs(&game, window, cx)));
    cx.run_until_parked();
    app.update(|cx| assert_eq!(cx.windows().len(), 2));
    let log_cx = &mut gpui::VisualTestContext::from_window(handle.into(), app);
    assert!(log_cx.debug_bounds("game-logs-window").is_some());
    handle.update(log_cx, |logs, _, _| {
        assert!(logs.logs.current.contains("current session"));
        assert!(logs.logs.previous.contains("prior session"));
        assert_eq!(logs.tab, crate::screens::library::logs::LogTab::Current);
    }).unwrap();
    let prev_btn = log_cx.debug_bounds("game-logs-tab-previous").unwrap();
    log_cx.simulate_click(prev_btn.center(), Modifiers::default());
    log_cx.run_until_parked();
    handle.update(log_cx, |logs, _, _| {
        assert_eq!(logs.tab, crate::screens::library::logs::LogTab::Previous);
    }).unwrap();
    let del_btn = log_cx.debug_bounds("game-logs-delete").unwrap();
    log_cx.simulate_click(del_btn.center(), Modifiers::default());
    log_cx.run_until_parked();
    let confirm_btn = log_cx.debug_bounds("game-logs-delete-confirm").unwrap();
    log_cx.simulate_click(confirm_btn.center(), Modifiers::default());
    log_cx.run_until_parked();
    assert!(!log_root.exists());
    log_cx.simulate_keystrokes("escape");
    log_cx.run_until_parked();
    app.update(|cx| assert_eq!(cx.windows().len(), 1));
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn prefix_uninstall_modal_toggles_options_and_executes_real_uninstall(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join(format!("peligames-uninstall-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let services = peligames_desktop::DesktopServices::open(root.join("profile")).unwrap();
    let runner = root.join("proton");
    std::fs::create_dir_all(&runner).unwrap();
    std::fs::write(runner.join("proton"), "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(
        runner.join("proton"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();

    let dir_only = root.join("games/only-entry");
    let exe_only = root.join("only.exe");
    std::fs::write(&exe_only, b"MZ\x90\0").unwrap();
    services
        .add_existing_game(peligames_desktop::installation::InstallationRequest {
            name: "Only Library".into(),
            directory: dir_only.to_string_lossy().into_owned(),
            executable: exe_only.to_string_lossy().into_owned(),
            proton: runner.to_string_lossy().into_owned(),
            cover_url: None,
        })
        .unwrap();
    std::fs::create_dir_all(dir_only.join("drive_c")).unwrap();
    std::fs::write(dir_only.join("drive_c/save.txt"), b"keep").unwrap();

    let dir_full = root.join("games/full-uninstall");
    let exe_full = root.join("full.exe");
    std::fs::write(&exe_full, b"MZ\x90\0").unwrap();
    services
        .add_existing_game(peligames_desktop::installation::InstallationRequest {
            name: "Full Uninstall".into(),
            directory: dir_full.to_string_lossy().into_owned(),
            executable: exe_full.to_string_lossy().into_owned(),
            proton: runner.to_string_lossy().into_owned(),
            cover_url: None,
        })
        .unwrap();

    let (view, cx) = cx
        .add_window_view(|window, cx| Shell::new(services.clone(), root.join("home"), window, cx));
    cx.update(|w, _| w.activate_window());
    view.update(cx, |s, cx| {
        s.preferences.reduce_motion = true;
        s.library_runtime.loaded = true;
        cx.notify();
    });
    cx.run_until_parked();

    let only_game = cx.update(|_, cx| {
        view.read(cx)
            .games
            .iter()
            .find(|g| g.info.name == "Only Library")
            .unwrap()
            .clone()
    });
    cx.update(|w, cx| view.update(cx, |s, cx| s.request_game_uninstall(&only_game, w, cx)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("prefix-uninstall-modal").is_some());

    let click = |cx: &mut gpui::VisualTestContext, selector: &'static str| {
        let pos = cx.debug_bounds(selector).unwrap().center();
        cx.simulate_click(pos, Modifiers::default());
    };

    // The original dialog requires an explicit choice before confirming.
    click(cx, "uninstall-confirm");
    cx.run_until_parked();
    cx.update(|_, cx| {
        let modal = view.read(cx).library_uninstall.modal.as_ref().unwrap();
        assert!(!modal.remove_prefix && !modal.remove_settings && !modal.remove_only);
    });

    // Library-only clears both destructive choices and preserves the files.
    click(cx, "uninstall-opt-prefix");
    click(cx, "uninstall-opt-settings");
    click(cx, "uninstall-opt-only-library");
    cx.run_until_parked();
    cx.update(|_, cx| {
        let modal = view.read(cx).library_uninstall.modal.as_ref().unwrap();
        assert!(modal.remove_only && !modal.remove_prefix && !modal.remove_settings);
    });
    click(cx, "uninstall-confirm");
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert!(!s.library_uninstall.is_open());
        assert!(s.games.iter().all(|g| g.info.name != "Only Library"));
    });
    assert!(dir_only.join("drive_c/save.txt").is_file());

    // Uninstall second game completely -> directory removed and details closed.
    let full_game = cx.update(|_, cx| {
        view.read(cx)
            .games
            .iter()
            .find(|g| g.info.name == "Full Uninstall")
            .unwrap()
            .clone()
    });
    cx.update(|w, cx| view.update(cx, |s, cx| s.request_game_uninstall(&full_game, w, cx)));
    cx.run_until_parked();
    click(cx, "uninstall-opt-prefix");
    click(cx, "uninstall-opt-settings");
    cx.run_until_parked();
    click(cx, "uninstall-confirm");
    cx.run_until_parked();
    assert!(!dir_full.exists());
    cx.update(|_, cx| assert!(view.read(cx).games.is_empty()));

    let _ = std::fs::remove_dir_all(&root);
}

/// The process that owns a session started by a test, as `--monitor-game` is for the launcher.
const MONITOR_PROFILE: &str = "PELIGAMES_TEST_MONITOR_PROFILE";
#[test]
fn execution_monitor_process() {
    let Some(root) = std::env::var_os(MONITOR_PROFILE).map(std::path::PathBuf::from) else {
        return;
    };
    let services = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
    services.set_direct_log_capture(true);
    // The test harness leaves its own line open before the report.
    println!();
    peligames_desktop::launch_request::run_monitor(&services, &root.join("home"));
}

fn execution_monitor(root: &std::path::Path) -> std::process::Command {
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command
        .args(["ui_tests::execution_monitor_process", "--exact", "--nocapture"])
        .env(MONITOR_PROFILE, root);
    command
}

#[gpui::test]
fn game_execution_starts_displays_timer_stops_and_reports_errors(cx: &mut gpui::TestAppContext) {
    let root = std::env::temp_dir().join(format!(
        "peligames-ui-execution-flow-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let runner = root.join("wine");
    std::fs::create_dir_all(runner.join("bin")).unwrap();
    let wine_script =
        "#!/bin/sh\npython3 -c 'import os; os.execv(\"/bin/sleep\", [\"execgame.exe\", \"30\"])'\n";
    std::fs::write(runner.join("bin/wine"), wine_script).unwrap();
    std::fs::write(runner.join("bin/wineserver"), "#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            runner.join("bin/wine"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        std::fs::set_permissions(
            runner.join("bin/wineserver"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }

    let services = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();

    let dir = root.join("games/exec-fixture");
    let exe = root.join("execgame.exe");
    std::fs::write(&exe, b"MZ\x90\0").unwrap();
    services
        .add_existing_game(peligames_desktop::installation::InstallationRequest {
            name: "Exec Fixture".into(),
            directory: dir.to_string_lossy().into_owned(),
            executable: exe.to_string_lossy().into_owned(),
            proton: runner.to_string_lossy().into_owned(),
            cover_url: None,
        })
        .unwrap();

    let (view, cx) = cx
        .add_window_view(|window, cx| Shell::new(services.clone(), root.join("home"), window, cx));
    cx.update(|w, _| w.activate_window());
    view.update(cx, |s, cx| {
        s.preferences.reduce_motion = true;
        s.library_runtime.loaded = true;
        cx.notify();
    });
    cx.run_until_parked();
    let cover_pos = cx.debug_bounds("library-cover-0").unwrap().center();
    cx.simulate_click(cover_pos, Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("details-play").is_some());

    let click = |cx: &mut gpui::VisualTestContext, selector: &'static str| {
        let pos = cx.debug_bounds(selector).unwrap().center();
        cx.simulate_click(pos, Modifiers::default());
    };

    // Start game from Details Spotlight button.
    view.update(cx, |s, _| s.library_execution.test_monitor = Some(execution_monitor(&root)));
    click(cx, "details-play");
    cx.run_until_parked();

    let mut reached_running = false;
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(120));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(260));
        cx.run_until_parked();
        let is_running = cx.update(|_, cx| {
            let s = view.read(cx);
            let game_id = s.games[0].id();
            s.library_execution.is_running(game_id)
        });
        if is_running && cx.debug_bounds("details-run-timer").is_some() {
            reached_running = true;
            break;
        }
    }
    assert!(
        reached_running,
        "Details header should display GameRunTimer when running: {:?}",
        cx.update(|_, cx| {
            let s = view.read(cx);
            (s.library_execution.statuses.clone(), s.chrome_ui.store.items.clone())
        })
    );

    // Stop active execution via #details-play toggle.
    click(cx, "details-play");
    cx.run_until_parked();
    let mut stopped = false;
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(260));
        cx.run_until_parked();
        let active = cx.update(|_, cx| view.read(cx).library_execution.any_active());
        if !active {
            stopped = true;
            break;
        }
    }
    assert!(stopped, "execution should settle cleanly after cancel");
    cx.update(|_, cx| {
        let s = view.read(cx);
        let game_id = s.games[0].id();
        assert!(!s.library_execution.is_active(game_id));
        assert!(s.library_execution.formatted_elapsed(game_id).is_none());
    });

    // Delete executable and try launching again -> surfaces error visibly without crashing.
    cx.update(|_, cx| {
        assert!(view.read(cx).chrome_ui.store.items.iter().all(|notice| notice.target != "error"));
    });
    std::fs::remove_file(&exe).unwrap();
    view.update(cx, |s, _| s.library_execution.test_monitor = Some(execution_monitor(&root)));
    click(cx, "details-play");
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert!(s.chrome_ui.store.items.iter().any(|notice| notice.target == "error"));
        let toast = s.chrome_ui.toasts.first().expect("the failure is visible");
        assert_eq!(toast.target, "error");
        assert_eq!(toast.source.as_deref(), Some("Exec Fixture"));
        let message = toast.message.as_deref().unwrap();
        assert!(message.starts_with("Arquivo Windows não encontrado"), "{message}");
    });

    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn copy_dialog_creates_real_full_copy_and_registers_in_library(cx: &mut gpui::TestAppContext) {
    let root = std::env::temp_dir().join(format!("peligames-ui-copy-flow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let app = root.join("app");
    let home = root.join("home");
    let games_dir = root.join("games");
    let orig = games_dir.join("OrigCopy");
    let runner = root.join("wine");
    std::fs::create_dir_all(&games_dir).unwrap();
    std::fs::create_dir_all(runner.join("bin")).unwrap();
    let exe = games_dir.join("game.exe");
    std::fs::write(&exe, b"MZ\x90\0").unwrap();
    std::fs::write(runner.join("bin/wine"), b"#!/bin/sh\nexit 0\n").unwrap();
    std::fs::write(runner.join("bin/wineserver"), b"#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            runner.join("bin/wine"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        std::fs::set_permissions(
            runner.join("bin/wineserver"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }

    let services = peligames_desktop::DesktopServices::open(app).unwrap();
    services
        .add_existing_game(peligames_desktop::installation::InstallationRequest {
            directory: orig.to_string_lossy().into_owned(),
            executable: exe.to_string_lossy().into_owned(),
            proton: runner.to_string_lossy().into_owned(),
            name: "Jogo Matriz".into(),
            cover_url: None,
        })
        .unwrap();
    std::fs::create_dir_all(orig.join("drive_c")).unwrap();

    let (view, cx) =
        cx.add_window_view(|window, cx| Shell::new(services.clone(), home.clone(), window, cx));
    cx.update(|w, _| w.activate_window());
    view.update(cx, |s, cx| {
        s.preferences.reduce_motion = true;
        s.library_runtime.loaded = true;
        cx.notify();
    });
    cx.run_until_parked();

    let click = |cx: &mut gpui::VisualTestContext, selector: &'static str| {
        let pos = cx.debug_bounds(selector).unwrap().center();
        cx.simulate_click(pos, Modifiers::default());
        cx.run_until_parked();
    };

    let cover_pos = cx.debug_bounds("library-cover-0").unwrap().center();
    cx.simulate_mouse_down(cover_pos, gpui::MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(cover_pos, gpui::MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
    click(cx, "cover-menu-duplicate");
    cx.run_until_parked();

    let mut ready = false;
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        cx.run_until_parked();
        ready = cx.update(|_, cx| {
            view.read(cx)
                .library_copy
                .modal
                .as_ref()
                .is_some_and(|m| m.options.is_some())
        });
        if ready {
            break;
        }
    }
    assert!(ready, "copy dialog options should resolve");
    assert!(cx.debug_bounds("game-copy-dialog").is_some());

    click(cx, "game-copy-ack");
    cx.run_until_parked();
    click(cx, "game-copy-confirm");

    let mut finished = false;
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        cx.run_until_parked();
        finished = cx.update(|_, cx| {
            let s = view.read(cx);
            !s.library_copy.is_open() && s.games.len() == 2
        });
        if finished {
            break;
        }
    }
    assert!(
        finished,
        "copy dialog should finish and reload library with both entries"
    );
    assert!(games_dir.join("Jogo Matriz (1)/copy.json").is_file());
    assert!(
        games_dir
            .join("Jogo Matriz (1)/.peligames-prefix")
            .is_file()
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn empty_library_addon_button_navigates_to_addon_hub(cx: &mut TestAppContext) {
    let root =
        std::env::temp_dir().join(format!("peligames-empty-nexus-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let services =
        peligames_desktop::DesktopServices::open(root.join("home/.config/PeliGames")).unwrap();
    let (view, cx) =
        cx.add_window_view(|window, cx| Shell::new(services, root.join("home"), window, cx));
    cx.update(|w, _| w.activate_window());
    view.update(cx, |s, cx| {
        s.preferences.reduce_motion = true;
        s.library_runtime.loaded = true;
        cx.notify();
    });
    cx.run_until_parked();

    let nexus_pos = cx
        .debug_bounds("library-empty-action-1")
        .expect("empty library nexus button should render")
        .center();
    cx.simulate_click(nexus_pos, Modifiers::default());
    cx.run_until_parked();
    view.update(cx, |s, _| {
        assert_eq!(s.route, Route::AddonHub);
    });
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn install_mode_runs_real_mock_installer_and_registers_library_entry(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;
    let root =
        std::env::temp_dir().join(format!("peligames-install-flow-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let home = root.join("home");
    let config = home.join(".config/PeliGames");
    let services = peligames_desktop::DesktopServices::open(config.clone()).unwrap();

    let runner = config.join("runners/proton/Wine-Mock");
    std::fs::create_dir_all(runner.join("bin")).unwrap();
    std::fs::write(
        runner.join("bin/wine"),
        "#!/bin/sh\n[ \"$1\" = wineboot ] && exit 0\nmkdir -p \"$WINEPREFIX/drive_c/Game\"\nprintf 'MZ' > \"$WINEPREFIX/drive_c/Game/Hollow.exe\"\n",
    )
    .unwrap();
    std::fs::write(runner.join("bin/wineserver"), "#!/bin/sh\nexit 0\n").unwrap();
    for bin in [runner.join("bin/wine"), runner.join("bin/wineserver")] {
        std::fs::set_permissions(bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let installer = root.join("GameSetup.exe");
    std::fs::write(&installer, b"MZinstaller").unwrap();
    let dest = root.join("Games/Hollow");

    let (view, cx) =
        cx.add_window_view(|window, cx| Shell::new(services.clone(), home.clone(), window, cx));
    cx.update(|w, _| w.activate_window());
    view.update(cx, |s, cx| {
        s.preferences.reduce_motion = true;
        s.library_runtime.loaded = true;
        s.route = Route::Install;
        s.choose_installation(Action::Install, cx);
        s.installation_runners = services.installation_runners(&home).unwrap();
        s.installation_proton = runner.to_string_lossy().into_owned();
        s.game_name
            .update(cx, |i, cx| i.set_content("Hollow".into(), cx));
        s.game_path.update(cx, |i, cx| {
            i.set_content(installer.to_string_lossy().into_owned(), cx)
        });
        s.game_directory.update(cx, |i, cx| {
            i.set_content(dest.to_string_lossy().into_owned(), cx)
        });
        cx.notify();
    });
    cx.run_until_parked();

    let submit = cx.debug_bounds("installation-submit").unwrap().center();
    cx.simulate_click(submit, Modifiers::default());

    let mut completed = false;
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        cx.run_until_parked();
        completed = cx.update(|_, cx| {
            let s = view.read(cx);
            s.route == Route::Library && s.games.iter().any(|g| g.info.name == "Hollow")
        });
        if completed {
            break;
        }
    }
    assert!(
        completed,
        "installer flow should complete and add game to library; err={:?}",
        cx.update(|_, cx| view.read(cx).message.clone())
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn launcher_wizard_comes_with_everything_chosen_and_registers_under_launchers_filter(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join(format!("peligames-launcher-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let home = root.join("home");
    let config = home.join(".config/PeliGames");
    let services = peligames_desktop::DesktopServices::open(config.clone()).unwrap();

    let runner = peligames_desktop::paths::layout::join(&config, "runners/wine").join("GE-Mock");
    std::fs::create_dir_all(runner.join("bin")).unwrap();
    std::fs::write(
        runner.join("bin/wine"),
        "#!/bin/sh\n[ \"$1\" = wineboot ] && exit 0\ncd \"$WINEPREFIX\"\nfolder='drive_c/Program Files/Electronic Arts/EA Desktop/EA Desktop'\nmkdir -p \"$folder\"\nprintf 'MZ' > \"$folder/EALauncher.exe\"\n",
    )
    .unwrap();
    std::fs::write(runner.join("bin/wineserver"), "#!/bin/sh\nexit 0\n").unwrap();
    for bin in [runner.join("bin/wine"), runner.join("bin/wineserver")] {
        std::fs::set_permissions(bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let installer = root.join("EAappInstaller.exe");
    std::fs::write(&installer, b"MZinstaller").unwrap();

    let (view, cx) =
        cx.add_window_view(|window, cx| Shell::new(services.clone(), home.clone(), window, cx));
    cx.update(|w, app| {
        w.activate_window();
        view.update(app, |s, cx| {
            s.preferences.reduce_motion = true;
            s.library_runtime.loaded = true;
            s.open_launcher_wizard("ea-app", w, cx);
            if let Some(w_state) = s.launcher_wizard.as_mut() {
                w_state.installer_override = Some(peligames_desktop::installation::DownloadedInstaller {
                    path: installer.clone(),
                    ..Default::default()
                });
            }
            cx.notify();
        });
    });

    let mut ready = false;
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        cx.run_until_parked();
        ready = cx.update(|_, cx| {
            view.read(cx)
                .launcher_wizard
                .as_ref()
                .is_some_and(|w| !w.destination.read(cx).content.is_empty())
                && view.read(cx).installation_proton == runner.to_string_lossy()
        });
        if ready {
            break;
        }
    }
    assert!(
        ready,
        "wizard should resolve mock runner and default destination"
    );
    assert!(cx.debug_bounds("launcher-wizard-dialog").is_some());

    let install_btn = cx.debug_bounds("launcher-wizard-install").unwrap().center();
    cx.simulate_click(install_btn, Modifiers::default());

    let mut done = false;
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        cx.run_until_parked();
        done = cx.update(|_, cx| {
            view.read(cx)
                .launcher_wizard
                .as_ref()
                .is_some_and(|w| w.completed)
        });
        if done {
            break;
        }
    }
    assert!(
        done,
        "launcher wizard should complete with the local installer"
    );
    let finish = cx.debug_bounds("launcher-wizard-done").unwrap().center();
    cx.simulate_click(finish, Modifiers::default());
    cx.run_until_parked();

    view.update(cx, |s, _| {
        assert!(s.launcher_wizard.is_none());
        assert_eq!(s.library_filter, "Launchers");
        assert!(
            s.games
                .iter()
                .any(|g| g.info.name == "EA app" && g.category.as_deref() == Some("Launchers"))
        );
    });

    // The next time it is recognised, and another copy is only made when asked for.
    cx.update(|w, app| view.update(app, |s, cx| s.open_launcher_wizard("ea-app", w, cx)));
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        cx.run_until_parked();
        if cx.debug_bounds("launcher-wizard-installed").is_some() {
            break;
        }
    }
    assert!(cx.debug_bounds("launcher-wizard-open").is_some());
    assert!(cx.debug_bounds("launcher-wizard-install").is_none());
    let another = cx.debug_bounds("launcher-wizard-another").unwrap().center();
    cx.simulate_click(another, Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("launcher-wizard-install").is_some());
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn drop_import_dialog_flows_from_choice_to_name_candidates_and_install_handoff(
    cx: &mut TestAppContext,
) {
    let root = std::env::temp_dir().join(format!("peligames-drop-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let game_dir = root.join("Celeste");
    std::fs::create_dir_all(&game_dir).unwrap();
    std::fs::write(game_dir.join("Celeste.exe"), b"MZpayload").unwrap();
    std::fs::write(game_dir.join("CrashReporter.exe"), b"MZhelper").unwrap();

    let services =
        peligames_desktop::DesktopServices::open(root.join("home/.config/PeliGames")).unwrap();
    let (view, cx) =
        cx.add_window_view(|window, cx| Shell::new(services, root.join("home"), window, cx));
    cx.update(|w, app| {
        w.activate_window();
        view.update(app, |s, cx| {
            s.preferences.reduce_motion = true;
            s.library_runtime.loaded = true;
            s.open_dropped_path(game_dir.clone(), w, cx);
        });
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("drop-import-dialog").is_some());

    let choice = cx.debug_bounds("drop-choice-add").unwrap().center();
    cx.simulate_click(choice, Modifiers::default());
    cx.run_until_parked();

    let next = cx.debug_bounds("drop-name-next").unwrap().center();
    cx.simulate_click(next, Modifiers::default());

    let mut found = false;
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        cx.run_until_parked();
        found = cx.update(|_, cx| {
            view.read(cx)
                .drop_import
                .as_ref()
                .is_some_and(|d| !d.loading && !d.candidates.is_empty())
        });
        if found {
            break;
        }
    }
    assert!(found, "drop dialog should resolve candidates");

    let candidate0 = cx.debug_bounds("drop-candidate-0").unwrap().center();
    cx.simulate_click(candidate0, Modifiers::default());
    cx.run_until_parked();

    view.update(cx, |s, cx| {
        assert!(s.drop_import.is_none());
        assert_eq!(s.route, Route::Install);
        assert!(s.installation_layout.action == Some(Action::Add));
        assert_eq!(s.game_name.read(cx).content.trim(), "Celeste");
        assert!(s.game_path.read(cx).content.ends_with("Celeste.exe"));
    });
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn external_launcher_games_render_badges_play_actions_and_details_metadata(
    cx: &mut TestAppContext,
) {
    let root = std::env::temp_dir().join(format!(
        "peligames-external-launchers-ui-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let home = root.join("home");
    let config = root.join("config");
    let write = |path: std::path::PathBuf, text: String| {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    let hero_dir = home.join("Games/HeroicSample");
    let hero_pfx = home.join("Prefixes/HeroicSample");
    let bottle = home.join(".local/share/bottles/bottles/Gaming");
    std::fs::create_dir_all(&hero_pfx).unwrap();
    write(hero_dir.join("game.exe"), "MZ".into());
    write(bottle.join("drive_c/Games/BottleSample/sample.exe"), "MZ".into());
    // The first scan of the library only keeps what the launchers still list.
    let heroic = home.join(".config/heroic");
    write(
        heroic.join("gog_store/installed.json"),
        serde_json::json!({"installed": [{
            "appName": "1454587428",
            "install_path": hero_dir,
            "executable": "game.exe",
            "platform": "windows"
        }]})
        .to_string(),
    );
    write(
        heroic.join("store_cache/gog_library.json"),
        serde_json::json!({"games": [{"app_name": "1454587428", "title": "Alpha Heroic"}]})
            .to_string(),
    );
    write(
        heroic.join("GamesConfig/1454587428.json"),
        serde_json::json!({"1454587428": {"winePrefix": hero_pfx}}).to_string(),
    );
    write(
        bottle.join("bottle.yml"),
        "Name: Gaming\nPath: Gaming\nExternal_Programs:\n  prog-1:\n    executable: sample.exe\n    name: Beta Bottles\n    path: 'C:\\Games\\BottleSample\\sample.exe'\n".into(),
    );

    let host = peligames_desktop::DesktopServices::open(config).unwrap();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host.clone(), home, w, cx));
    cx.update(|w, _| w.activate_window());
    view.update(cx, |s, cx| {
        s.preferences.reduce_motion = true;
        s.library_runtime.loaded = true;
        cx.notify();
    });
    cx.run_until_parked();

    assert!(cx.debug_bounds("library-cover-0").is_some());
    assert!(cx.debug_bounds("library-cover-1").is_some());
    cx.update(|_, cx| {
        let found: Vec<_> = view
            .read(cx)
            .games
            .iter()
            .map(|g| (g.info.name.as_str(), g.info.launcher.as_str(), g.is_launchable()))
            .collect();
        assert_eq!(found, [("Alpha Heroic", "Heroic", true), ("Beta Bottles", "Bottles", true)]);
    });

    // Open Heroic game details and verify folder + prefix + executable tiles appear.
    let cover = cx.debug_bounds("library-cover-0").unwrap();
    cx.simulate_click(cover.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert!(matches!(s.route, Route::Game(0)));
        assert!(s.games[0].is_launchable());
    });
    assert!(cx.debug_bounds("details-play").is_some());
    let overview = cx.debug_bounds("details-home-Overview").unwrap();
    cx.simulate_click(overview.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("details-path-game").is_some());
    assert!(cx.debug_bounds("details-path-prefix").is_some());
    assert!(cx.debug_bounds("details-path-executable").is_some());

    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn effects_tab_unlocks_with_discord_benefit_and_hold_to_launch_wires_all_paths(
    cx: &mut TestAppContext,
) {
    use crate::screens::interface::InterfaceTab;
    use gpui::MouseButton;
    use peligames_desktop::{
        GameInfo, connections::Service, interface::LaunchEffect, library::LibraryGame,
    };

    let root = std::env::temp_dir().join(format!(
        "peligames-launch-effects-ui-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let home = root.join("home");
    let config = root.join("config");
    let game_dir = home.join("Games/EffectSample");
    let non_launchable_dir = home.join("Games/NonLaunchable");
    std::fs::create_dir_all(&game_dir).unwrap();
    std::fs::create_dir_all(&non_launchable_dir).unwrap();
    std::fs::write(game_dir.join("game.exe"), b"MZ").unwrap();

    let host = peligames_desktop::DesktopServices::open(config).unwrap();
    let mut launchable = LibraryGame::from_info(GameInfo {
        name: "Alpha Effect".into(),
        path: game_dir.to_string_lossy().into_owned(),
        app_id: None,
        cover_url: None,
        launcher: "PeliGames".into(),
    });
    launchable.executable = Some(game_dir.join("game.exe").to_string_lossy().into_owned());
    launchable.platform = Some("proton".into());
    host.add_library_entry(launchable).unwrap();

    // Faugus lists this one without an identifier, so it can be seen but not started.
    let faugus = home.join(".local/share/faugus-launcher");
    std::fs::create_dir_all(&faugus).unwrap();
    std::fs::write(
        faugus.join("games.json"),
        serde_json::json!([{
            "title": "Beta Display Only",
            "path": non_launchable_dir.join("game.exe")
        }])
        .to_string(),
    )
    .unwrap();

    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host.clone(), home, w, cx));
    cx.update(|w, _| w.activate_window());
    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        s.connections.loaded = true;
        s.settings_page = SettingsPage::Interface;
        s.interface_tab = InterfaceTab::Effects;
        s.navigate(Route::Settings, cx);
    });
    cx.run_until_parked();

    // Without Discord benefit, exclusive effect selection falls back and refuses unlock.
    let shatter_btn = cx.debug_bounds("interface-effect-shatter").unwrap();
    cx.simulate_click(shatter_btn.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        host.preferences().unwrap().interface.launch_effect,
        LaunchEffect::Smooth
    );

    // Grant valid Discord benefit claim in session state and verify selection persists.
    view.update(cx, |s, cx| {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let card = &mut s.connections.cards[Service::Discord.index()];
        card.connected = true;
        card.benefit = Some("booster".into());
        card.expires = Some(now_ms + 600_000);
        assert!(s.discord_entitled());
        cx.notify();
    });
    cx.run_until_parked();

    for (selector, expected) in [
        ("interface-effect-shatter", LaunchEffect::Shatter),
        ("interface-effect-freeze", LaunchEffect::Freeze),
        ("interface-effect-aquarium", LaunchEffect::Aquarium),
        ("interface-effect-penguin", LaunchEffect::Penguin),
        ("interface-effect-particles", LaunchEffect::Particles),
        ("interface-effect-shrink", LaunchEffect::Shrink),
    ] {
        let btn = cx.debug_bounds(selector).unwrap();
        cx.simulate_click(btn.center(), Modifiers::default());
        cx.run_until_parked();
        assert_eq!(
            host.preferences().unwrap().interface.launch_effect,
            expected
        );
    }

    // Navigate back to library and verify non-launchable and Disabled guards.
    view.update(cx, |s, cx| {
        s.navigate(Route::Library, cx);
    });
    cx.run_until_parked();

    // Hold beyond feedback delay, then move > 10px: cancels hold and suppresses details click.
    let cover_0 = cx.debug_bounds("library-cover-0").unwrap();
    cx.simulate_mouse_down(cover_0.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.background_executor
        .advance_clock(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert!(s.cover_hold.as_ref().is_some_and(|h| h.feedback_active));
    });
    cx.simulate_mouse_move(
        cover_0.center() + point(px(18.), px(0.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.run_until_parked();
    cx.simulate_mouse_up(
        cover_0.center() + point(px(18.), px(0.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert!(s.cover_hold.is_none());
        assert!(s.launch_teleport.is_none());
        assert_eq!(s.route, Route::Library);
    });

    // Non-launchable card (index 1) must not enter hold state.
    cx.update(|_, cx| assert!(!view.read(cx).games[1].is_launchable()));
    let cover_1 = cx.debug_bounds("library-cover-1").unwrap();
    cx.simulate_mouse_down(cover_1.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(view.read(cx).cover_hold.is_none());
    });
    cx.simulate_mouse_up(cover_1.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    view.update(cx, |s, cx| {
        s.navigate(Route::Library, cx);
    });
    cx.run_until_parked();

    // Hold for full feedback + animation duration -> opens LaunchTeleport overlay.
    let cover_0 = cx.debug_bounds("library-cover-0").unwrap();
    cx.simulate_mouse_down(cover_0.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.background_executor
        .advance_clock(std::time::Duration::from_millis(260));
    cx.run_until_parked();
    cx.background_executor
        .advance_clock(std::time::Duration::from_millis(1250));
    cx.run_until_parked();

    cx.update(|_, cx| {
        let s = view.read(cx);
        assert!(s.cover_hold.is_none());
        let tp = s.launch_teleport.as_ref().expect("launch teleport active");
        assert_eq!(tp.game.info.name, "Alpha Effect");
    });
    assert!(cx.debug_bounds("cover-launch-overlay").is_some());
    assert!(cx.debug_bounds("cover-launch-message").is_some());
    let cancel_bounds = cx.debug_bounds("cover-launch-cancel").unwrap();

    // Clicking Cancel aborts launch cleanly without starting the game.
    cx.simulate_click(cancel_bounds.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert!(s.launch_teleport.is_none());
        assert!(s.library_execution.pending_path.is_none());
    });

    // Test every active effect with reduced motion enabled + Escape cancellation.
    for effect in [
        LaunchEffect::Smooth,
        LaunchEffect::Shatter,
        LaunchEffect::Freeze,
        LaunchEffect::Aquarium,
        LaunchEffect::Penguin,
        LaunchEffect::Particles,
        LaunchEffect::Shrink,
    ] {
        view.update(cx, |s, cx| {
            s.preferences.reduce_motion = true;
            s.preferences.interface.launch_effect = effect;
            cx.notify();
        });
        cx.run_until_parked();
        let cover_0 = cx.debug_bounds("library-cover-0").unwrap();
        cx.simulate_mouse_down(cover_0.center(), MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        cx.background_executor
            .advance_clock(std::time::Duration::from_millis(260));
        cx.run_until_parked();
        cx.background_executor
            .advance_clock(std::time::Duration::from_millis(1250));
        cx.run_until_parked();
        assert!(cx.debug_bounds("cover-launch-overlay").is_some());

        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert!(view.read(cx).launch_teleport.is_none());
        });
    }

    // Hold on an already running game stops it immediately without opening teleport overlay.
    view.update(cx, |s, cx| {
        s.preferences.interface.launch_effect = LaunchEffect::Smooth;
        s.library_execution
            .statuses
            .push(peligames_desktop::execution::ExecutionStatus {
                id: "exec-run-1".into(),
                path: s.games[0].id().to_string(),
                state: "running".into(),
                log: String::new(),
                error: None,
            });
        cx.notify();
    });
    cx.run_until_parked();
    // The service knows no such session, so the stop ends as soon as it is refused.
    let stopping = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen = stopping.clone();
    cx.update(|_, cx| {
        cx.observe(&view, move |view, cx| {
            let s = view.read(cx);
            seen.set(seen.get() || s.library_execution.is_stopping(s.games[0].id()));
        })
        .detach();
    });
    let cover_0 = cx.debug_bounds("library-cover-0").unwrap();
    cx.simulate_mouse_down(cover_0.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.background_executor
        .advance_clock(std::time::Duration::from_millis(260));
    cx.run_until_parked();
    cx.background_executor
        .advance_clock(std::time::Duration::from_millis(1250));
    cx.run_until_parked();
    assert!(stopping.get(), "holding the cover of a running game must stop it");
    cx.update(|_, cx| assert!(view.read(cx).launch_teleport.is_none()));
    view.update(cx, |s, cx| {
        s.library_execution.statuses.clear();
        s.library_execution.cancelling_path = None;
        s.library_execution.pending_path = None;
        cx.notify();
    });

    // Disabled effect never triggers hold or teleport.
    view.update(cx, |s, cx| {
        s.preferences.interface.launch_effect = LaunchEffect::Disabled;
        cx.notify();
    });
    cx.run_until_parked();
    let cover_0 = cx.debug_bounds("library-cover-0").unwrap();
    cx.simulate_mouse_down(cover_0.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(view.read(cx).cover_hold.is_none());
    });
    cx.simulate_mouse_up(cover_0.center(), MouseButton::Left, Modifiers::default());

    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn cover_hold_survives_pointer_jitter_and_cancels_cleanly_on_release(cx: &mut TestAppContext) {
    use gpui::MouseButton;
    use peligames_desktop::{
        GameInfo, connections::Service, interface::LaunchEffect, library::LibraryGame,
    };

    let root = std::env::temp_dir().join(format!(
        "peligames-cover-hold-jitter-ui-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let home = root.join("home");
    let config = root.join("config");
    let game_dir = home.join("Games/HoldSample");
    std::fs::create_dir_all(&game_dir).unwrap();
    std::fs::write(game_dir.join("game.exe"), b"MZ").unwrap();

    let host = peligames_desktop::DesktopServices::open(config).unwrap();
    let mut launchable = LibraryGame::from_info(GameInfo {
        name: "Alpha Hold".into(),
        path: game_dir.to_string_lossy().into_owned(),
        app_id: None,
        cover_url: None,
        launcher: "PeliGames".into(),
    });
    launchable.executable = Some(game_dir.join("game.exe").to_string_lossy().into_owned());
    launchable.platform = Some("proton".into());
    host.add_library_entry(launchable).unwrap();

    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host.clone(), home, w, cx));
    cx.update(|w, _| w.activate_window());
    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        s.connections.loaded = true;
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let card = &mut s.connections.cards[Service::Discord.index()];
        card.connected = true;
        card.benefit = Some("booster".into());
        card.expires = Some(now_ms + 600_000);
        s.preferences.reduce_motion = false;
        s.preferences.interface.launch_effect = LaunchEffect::Shatter;
        s.navigate(Route::Library, cx);
    });
    cx.run_until_parked();

    let cover_0 = cx.debug_bounds("library-cover-0").unwrap();

    // 1. Hover, press, and jitter < 10px: GPUI emits on_hover(false) because pending_mouse_down
    //    is active, yet hold must survive and complete into LaunchTeleport.
    cx.simulate_mouse_move(cover_0.center(), None, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_mouse_down(cover_0.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_mouse_move(
        cover_0.center() + point(px(3.0), px(-2.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(view.read(cx).cover_hold.is_some());
    });
    cx.background_executor
        .advance_clock(std::time::Duration::from_millis(260));
    cx.run_until_parked();
    cx.simulate_mouse_move(
        cover_0.center() + point(px(-4.0), px(3.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(
            view.read(cx)
                .cover_hold
                .as_ref()
                .is_some_and(|h| h.feedback_active)
        );
    });
    cx.background_executor
        .advance_clock(std::time::Duration::from_millis(1250));
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(view.read(cx).launch_teleport.is_some());
    });
    cx.simulate_mouse_up(
        cover_0.center() + point(px(-4.0), px(3.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(view.read(cx).launch_teleport.is_none());
    });

    // 2. Release inside cover after feedback (>250ms, <1450ms): must cancel hold cleanly
    //    (not still complete into LaunchTeleport) and suppress details click on that release.
    let cover_0 = cx.debug_bounds("library-cover-0").unwrap();
    cx.simulate_mouse_down(cover_0.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.background_executor
        .advance_clock(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    cx.simulate_mouse_up(cover_0.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert!(s.cover_hold.is_none());
        assert_eq!(s.route, Route::Library);
    });
    cx.background_executor
        .advance_clock(std::time::Duration::from_millis(1300));
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert!(s.launch_teleport.is_none());
        assert_eq!(s.route, Route::Library);
    });

    // 3. Drag >=10px off the cover after feedback and release outside: next click must still
    //    open game details without being eaten by stale suppress_hold_click.
    let cover_0 = cx.debug_bounds("library-cover-0").unwrap();
    cx.simulate_mouse_down(cover_0.center(), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.background_executor
        .advance_clock(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    cx.simulate_mouse_move(
        point(cover_0.right() + px(24.0), cover_0.center().y),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.run_until_parked();
    cx.simulate_mouse_up(
        point(cover_0.right() + px(24.0), cover_0.center().y),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert!(s.cover_hold.is_none());
        assert!(s.suppress_hold_click.is_none());
    });

    cx.simulate_click(cover_0.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).route, Route::Game(0));
    });

    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn discord_benefits_unlock_exclusive_themes_and_the_benefits_of_connections(cx: &mut TestAppContext) {
    use crate::screens::interface::InterfaceTab;
    use peligames_desktop::{
        connections::Service,
        interface::{InterfaceTheme, LaunchEffect},
    };
    let root = std::env::temp_dir().join(format!(
        "peligames-discord-benefits-ui-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let config = root.join("config");
    let home = root.join("home");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::create_dir_all(&home).unwrap();

    let host = peligames_desktop::DesktopServices::open(config).unwrap();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host.clone(), home, w, cx));
    cx.update(|w, _| w.activate_window());
    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        s.connections.loaded = true;
        s.settings_page = SettingsPage::Interface;
        s.interface_tab = InterfaceTab::Themes;
        s.navigate(Route::Settings, cx);
    });
    cx.run_until_parked();

    // Without Discord benefit, exclusive themes are locked and keep Standard active.
    for selector in ["interface-theme-hackerman", "interface-theme-neon-wave"] {
        let btn = cx.debug_bounds(selector).unwrap();
        cx.simulate_click(btn.center(), Modifiers::default());
        cx.run_until_parked();
        assert_eq!(
            host.preferences().unwrap().interface.theme,
            InterfaceTheme::Standard
        );
        cx.update(|_, cx| {
            assert_eq!(crate::widgets::palette(cx).theme, InterfaceTheme::Standard);
        });
    }

    // Sidebar Discord reproduces the public community widget, independently of account benefits.
    view.update(cx, |s, cx| {
        s.activate_navigation(NavDestination::Page(Route::Discord), cx);
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("discord-panel-modal").is_some());
    assert!(cx.debug_bounds("discord-panel-join").is_some());
    assert!(cx.debug_bounds("connections-benefits-on").is_none());
    let close = cx.debug_bounds("discord-panel-close").unwrap();
    cx.simulate_click(close.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| assert!(!view.read(cx).discord_panel_open));

    // Grant YouTube member Discord benefit: unlocks Hackerman, NeonWave and the benefits of Connections.
    view.update(cx, |s, cx| {
        s.route = Route::Settings;
        s.settings_page = SettingsPage::Connections;
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let card = &mut s.connections.cards[Service::Discord.index()];
        card.connected = true;
        card.in_server = true;
        card.benefit = Some("youtube".into());
        card.expires = Some(now_ms + 600_000);
        s.apply_interface_palette(cx);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("connections-benefits-on").is_some());

    // Public community panel stays the same while entitled and closes on Escape.
    view.update(cx, |s, cx| {
        s.activate_navigation(NavDestination::Page(Route::Discord), cx);
    });
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).discord_panel_open));
    assert!(cx.debug_bounds("discord-panel-join").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.update(|_, cx| assert!(!view.read(cx).discord_panel_open));

    // Community screen keeps CRT status bar free of the standalone text pill while rendering the CRT frame.
    view.update(cx, |s, cx| {
        s.navigate(Route::Community, cx);
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("matrix-crt-screen").is_some());
    assert!(cx.debug_bounds("connections-benefits-on").is_none());

    // Select Hackerman and NeonWave themes cleanly while entitled.
    view.update(cx, |s, cx| {
        s.settings_page = SettingsPage::Interface;
        s.interface_tab = InterfaceTab::Themes;
        s.navigate(Route::Settings, cx);
    });
    cx.run_until_parked();

    let hackerman_btn = cx.debug_bounds("interface-theme-hackerman").unwrap();
    cx.simulate_click(hackerman_btn.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        host.preferences().unwrap().interface.theme,
        InterfaceTheme::Hackerman
    );
    cx.update(|_, cx| {
        let p = crate::widgets::palette(cx);
        assert_eq!(p.theme, InterfaceTheme::Hackerman);
        assert_eq!(p.accent, 0x269b54);
        assert_eq!(p.background, 0x020905);
        assert!(!p.light);
    });

    let neon_btn = cx.debug_bounds("interface-theme-neon-wave").unwrap();
    cx.simulate_click(neon_btn.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        host.preferences().unwrap().interface.theme,
        InterfaceTheme::NeonWave
    );
    cx.update(|_, cx| {
        let p = crate::widgets::palette(cx);
        assert_eq!(p.theme, InterfaceTheme::NeonWave);
        assert_eq!(p.background, 0x080918);
        assert!(!p.light);
    });

    // Also equip an exclusive launch effect, then simulate expiry -> revokes active palette and effect immediately.
    view.update(cx, |s, cx| {
        s.preferences.interface.launch_effect = LaunchEffect::Freeze;
        assert_eq!(s.effective_launch_effect(), LaunchEffect::Freeze);
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        s.connections.cards[Service::Discord.index()].expires = Some(now_ms.saturating_sub(1));
        assert!(s.expire_connection_benefits(cx));
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert!(!s.discord_entitled());
        assert_eq!(crate::widgets::palette(cx).theme, InterfaceTheme::Standard);
        assert_eq!(s.effective_launch_effect(), LaunchEffect::Smooth);
    });

    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn matrix_welcome_screen_storage_and_signin_ui(cx: &mut TestAppContext) {
    use peligames_desktop::connections::Service;
    let root = std::env::temp_dir().join(format!(
        "peligames-matrix-welcome-ui-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let config = root.join("config");
    let home = root.join("home");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::create_dir_all(&home).unwrap();

    let host = peligames_desktop::DesktopServices::open(config).unwrap();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host.clone(), home, w, cx));
    cx.update(|w, _| w.activate_window());
    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        s.connections.loaded = true;
        s.open_matrix_chat(cx);
    });
    cx.run_until_parked();

    assert!(cx.debug_bounds("matrix-crt-screen").is_some());
    assert!(cx.debug_bounds("matrix-welcome-signin").is_some());
    assert!(cx.debug_bounds("matrix-welcome-storage-keyring").is_some());
    assert!(cx.debug_bounds("matrix-welcome-storage-temp").is_some());

    let temp_btn = cx.debug_bounds("matrix-welcome-storage-temp").unwrap();
    cx.simulate_click(temp_btn.center(), Modifiers::default());
    cx.run_until_parked();
    cx.background_executor
        .advance_clock(std::time::Duration::from_millis(150));
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(view.read(cx).connections.cards[Service::Matrix.index()].temporary);
    });

    // When session is locked/connected or pending, storage toggle controls remain rendered without keyring writes.
    assert!(cx.debug_bounds("matrix-welcome-storage-keyring").is_some());
    assert!(cx.debug_bounds("matrix-welcome-storage-temp").is_some());

    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn matrix_authenticated_channels_chat_reactions_and_modals_ui(cx: &mut TestAppContext) {
    use crate::screens::community::{channels::ChannelEditTab, settings::SettingsTab};
    use peligames_desktop::{
        connections::Service,
        matrix::{ChatMessage, MatrixPresence, ROOM, RoomSyncDelta, SyncResult, TimelineItem},
    };
    use std::collections::{BTreeMap, HashMap};

    let root =
        std::env::temp_dir().join(format!("peligames-matrix-chat-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let config = root.join("config");
    let home = root.join("home");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::create_dir_all(&home).unwrap();

    let host = peligames_desktop::DesktopServices::open(config).unwrap();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host.clone(), home, w, cx));
    cx.update(|w, _| w.activate_window());
    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        s.connections.loaded = true;
        s.connections.cards[Service::Matrix.index()].connected = true;
        s.connections.cards[Service::Matrix.index()].name = Some("@bob:matrix.org".into());

        let mut names = HashMap::new();
        names.insert("@alice:matrix.org".into(), "Alice".into());
        names.insert("@bob:matrix.org".into(), "Bob".into());

        let mut presence = HashMap::new();
        presence.insert(
            "@alice:matrix.org".into(),
            (MatrixPresence::Online, Some("Jogando Hades II".into())),
        );
        presence.insert("@bob:matrix.org".into(), (MatrixPresence::Online, None));

        let initial = SyncResult {
            next_batch: "s1".into(),
            filter_id: Some("f1".into()),
            me: "@bob:matrix.org".into(),
            presence: presence.clone(),
            ignored_users: Some(vec![]),
            joined: vec![
                RoomSyncDelta {
                    room_id: ROOM.into(),
                    name: Some("Pelicanux".into()),
                    topic: Some("Chat geral".into()),
                    room_type: Some(None),
                    encrypted: false,
                    space_children: HashMap::new(),
                    power_levels: None,
                    create_event: None,
                    state_events: vec![],
                    timeline_events: vec![],
                    timeline_prev_batch: Some("p0".into()),
                    display_names: names.clone(),
                    joined_users: vec!["@alice:matrix.org".into(), "@bob:matrix.org".into()],
                    left_users: vec![],
                    call_members_updates: HashMap::new(),
                    typing_users: Some(vec![]),
                    unread_count: Some(0),
                    highlight_count: Some(0),
                    mention_alerts: vec![],
                },
                RoomSyncDelta {
                    room_id: "!voice:matrix.org".into(),
                    name: Some("Voz Geral".into()),
                    topic: Some("".into()),
                    room_type: Some(Some("org.matrix.msc3417.call".into())),
                    encrypted: false,
                    space_children: HashMap::new(),
                    power_levels: None,
                    create_event: None,
                    state_events: vec![],
                    timeline_events: vec![],
                    timeline_prev_batch: None,
                    display_names: HashMap::new(),
                    joined_users: vec!["@bob:matrix.org".into()],
                    left_users: vec![],
                    call_members_updates: HashMap::new(),
                    typing_users: None,
                    unread_count: None,
                    highlight_count: None,
                    mention_alerts: vec![],
                },
            ],
            friends: Default::default(),
            temporary: Default::default(),
            invited_rooms: vec![],
            left_rooms: vec![],
        };
        let init_mentions = s.community.apply_sync_result(initial);
        assert!(init_mentions.is_empty());

        let follow = SyncResult {
            next_batch: "s2".into(),
            filter_id: None,
            me: "@bob:matrix.org".into(),
            presence: HashMap::new(),
            ignored_users: None,
            joined: vec![RoomSyncDelta {
                room_id: ROOM.into(),
                name: None,
                topic: None,
                room_type: None,
                encrypted: false,
                space_children: HashMap::new(),
                power_levels: None,
                create_event: None,
                state_events: vec![],
                timeline_events: vec![TimelineItem::Message(ChatMessage {
                    id: "$msg1".into(),
                    sender: "@alice:matrix.org".into(),
                    ts: 1_700_000_000_000,
                    msgtype: "m.text".into(),
                    body: "E aí @bob, bora jogar?".into(),
                    edited: false,
                    reply_to: None,
                    url: None,
                    thumbnail_url: None,
                    mimetype: None,
                    filename: None,
                    size: None,
                    game: None,
                    more: vec![],
                    reactions: BTreeMap::new(),
                })],
                timeline_prev_batch: None,
                display_names: HashMap::new(),
                joined_users: vec![],
                left_users: vec![],
                call_members_updates: HashMap::new(),
                typing_users: None,
                unread_count: None,
                highlight_count: None,
                mention_alerts: vec![],
            }],
            friends: Default::default(),
            temporary: Default::default(),
            invited_rooms: vec![],
            left_rooms: vec![],
        };
        let mentions = s.community.apply_sync_result(follow);
        assert_eq!(mentions.len(), 1);
        assert_eq!(mentions[0].0, ROOM);

        if let Some(r) = s.community.channels.rooms.get_mut(ROOM) {
            r.info.can_send = true;
            r.info.my_power = 100;
            r.info.can_manage = true;
        }
        s.open_matrix_chat(cx);
    });
    cx.run_until_parked();

    assert!(cx.debug_bounds("matrix-lcd-strip").is_some());
    assert!(cx.debug_bounds("matrix-panel-settings").is_some());
    assert!(cx.debug_bounds("matrix-send-btn").is_some());

    view.update(cx, |s, cx| {
        s.community
            .chat
            .composer
            .update(cx, |i, cx| i.set_content("Partiu!".to_string(), cx));
    });
    cx.run_until_parked();
    let send_btn = cx.debug_bounds("matrix-send-btn").unwrap();
    cx.simulate_click(send_btn.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        let msgs = &s.community.channels.rooms.get(ROOM).unwrap().messages;
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[1].body, "Partiu!");
        assert!(s.community.chat.composer.read(cx).content.is_empty());
    });

    view.update(cx, |s, cx| {
        s.toggle_matrix_reaction("$msg1".into(), "🔥".into(), cx);
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let msgs = &view
            .read(cx)
            .community
            .channels
            .rooms
            .get(ROOM)
            .unwrap()
            .messages;
        assert_eq!(msgs[0].reactions.get("🔥").map(Vec::len), Some(1));
    });

    let settings_btn = cx.debug_bounds("matrix-panel-settings").unwrap();
    cx.simulate_click(settings_btn.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("matrix-settings-dialog").is_some());
    view.update(cx, |s, cx| {
        if let Some(m) = &mut s.community.settings.settings_modal {
            m.tab = SettingsTab::Shortcuts;
        }
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).community.settings.settings_modal.is_none()));

    view.update(cx, |s, cx| {
        s.open_channel_settings(ROOM.into(), ChannelEditTab::Overview, cx);
        if let Some(m) = &mut s.community.channels.channel_settings_modal {
            m.loading = false;
            m.tab = ChannelEditTab::Permissions;
        }
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("matrix-channel-settings-dialog").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(
            view.read(cx)
                .community
                .channels
                .channel_settings_modal
                .is_none()
        )
    });

    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn matrix_channel_settings_save_only_changes_and_report_failures_ui(cx: &mut TestAppContext) {
    use crate::screens::community::channels::ChannelEditTab;
    use peligames_desktop::matrix::ChannelSettings;
    use std::collections::HashMap;

    let root = std::env::temp_dir().join(format!(
        "peligames-matrix-settings-ui-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let config = root.join("config");
    let home = root.join("home");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let host = peligames_desktop::DesktopServices::open(config).unwrap();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host.clone(), home, w, cx));
    cx.update(|w, _| w.activate_window());

    let settings = ChannelSettings {
        name: "Geral".into(),
        topic: "Conversa".into(),
        join_rule: "restricted".into(),
        voice: false,
        my_power: 100,
        users_default: 0,
        permissions: HashMap::from([("send".into(), 0)]),
        users: vec![("@admin:x".into(), 100), ("@mod:x".into(), 50)],
        creators: vec![],
        needs: HashMap::from([("power_levels".into(), 100)]),
    };
    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        s.connections.loaded = true;
        s.open_matrix_chat(cx);
        s.open_channel_settings("!room:x".into(), ChannelEditTab::Roles, cx);
        let m = s.community.channels.channel_settings_modal.as_mut().unwrap();
        m.load(settings.clone(), cx);
        assert!(m.pending_change(cx).is_none());
        cx.notify();
    });
    cx.run_until_parked();

    // One's own role does not move; the moderator's does, and only it is sent.
    for toggle in ["mcs-role-toggle-0", "mcs-role-toggle-1"] {
        let bounds = cx.debug_bounds(toggle).unwrap();
        cx.simulate_click(bounds.center(), Modifiers::default());
        cx.run_until_parked();
    }
    view.update(cx, |s, cx| {
        let m = s.community.channels.channel_settings_modal.as_mut().unwrap();
        let change = m.pending_change(cx).unwrap();
        assert_eq!(change.users, HashMap::from([("@mod:x".into(), None)]));
        assert!(change.name.is_none() && change.permissions.is_empty());

        // Another tab sends its own fields, not the role still being edited.
        m.tab = ChannelEditTab::Overview;
        assert!(m.pending_change(cx).is_none());
        m.name_input
            .update(cx, |i, cx| i.set_content("Novo".into(), cx));
        m.topic_input
            .update(cx, |i, cx| i.set_content("Outro".into(), cx));
        let change = m.pending_change(cx).unwrap();
        assert_eq!(change.name.as_deref(), Some("Novo"));
        assert!(change.join_rule.is_none() && change.users.is_empty());

        // The name was saved and the topic was refused: the draft stays, and the
        // next attempt sends only what is missing.
        m.saving = true;
        let current = ChannelSettings {
            name: "Novo".into(),
            ..settings.clone()
        };
        s.finish_channel_settings_save(
            Err("Falhou.".into()),
            Some(current),
            "channel_updated_on_matrix",
            cx,
        );
        let m = s.community.channels.channel_settings_modal.as_ref().unwrap();
        assert_eq!(m.error.as_deref(), Some("Falhou."));
        assert!(!m.saving);
        let change = m.pending_change(cx).unwrap();
        assert!(change.name.is_none());
        assert_eq!(change.topic.as_deref(), Some("Outro"));

        // A failure that arrives after the window was closed is still shown.
        s.community.channels.channel_settings_modal = None;
        s.finish_channel_settings_save(
            Err("Falhou.".into()),
            None,
            "channel_updated_on_matrix",
            cx,
        );
        assert_eq!(s.message.as_deref(), Some("Falhou."));
    });
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn matrix_mentions_respect_do_not_disturb_ui(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!("peligames-matrix-dnd-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let config = root.join("config");
    let home = root.join("home");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let host = peligames_desktop::DesktopServices::open(config).unwrap();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host.clone(), home, w, cx));

    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        s.connections.loaded = true;
        s.community.session.user_id = Some("@bob:matrix.org".into());
        // Volume zero: the sound is requested without reaching an audio device.
        s.preferences.connections.sound_enabled = true;
        s.preferences.connections.sound_volume = 0;
        for (index, (presence, alerts)) in [
            ("dnd", false),
            ("online", true),
            ("unavailable", true),
            ("offline", true),
        ]
        .into_iter()
        .enumerate()
        {
            s.preferences
                .matrix
                .presence
                .insert("@bob:matrix.org".into(), presence.into());
            s.chrome_ui.toasts.clear();
            s.community.session.sound_task = None;
            s.notify_matrix_mention(
                "!room:matrix.org".into(),
                format!("$event{index}"),
                "Geral".into(),
                "Alice".into(),
                format!("oi @bob {index}"),
                cx,
            );
            assert_eq!(!s.chrome_ui.toasts.is_empty(), alerts, "{presence}");
            assert_eq!(s.community.session.sound_task.is_some(), alerts, "{presence}");
            // The bell keeps every mention, unread.
            assert_eq!(s.chrome_ui.store.items.len(), index + 1, "{presence}");
            assert!(s.chrome_ui.store.items[0].unread, "{presence}");
        }
    });
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn matrix_voice_call_stage_video_fullscreen_indicator_and_dock_ui(cx: &mut TestAppContext) {
    use crate::screens::community::{call::VoicePhase, sharing::ScreenSharePhase};
    use peligames_desktop::{
        connections::Service,
        matrix::{RoomSyncDelta, SyncResult, stage},
    };
    use std::collections::HashMap;

    let root =
        std::env::temp_dir().join(format!("peligames-matrix-voice-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let config = root.join("config");
    let home = root.join("home");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::create_dir_all(&home).unwrap();

    let host = peligames_desktop::DesktopServices::open(config).unwrap();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host.clone(), home, w, cx));
    cx.update(|w, _| w.activate_window());
    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        s.connections.loaded = true;
        s.connections.cards[Service::Matrix.index()].connected = true;
        s.connections.cards[Service::Matrix.index()].name = Some("@bob:matrix.org".into());

        s.community.apply_sync_result(SyncResult {
            next_batch: "s1".into(),
            filter_id: None,
            me: "@bob:matrix.org".into(),
            presence: HashMap::new(),
            ignored_users: None,
            joined: vec![RoomSyncDelta {
                room_id: "!voice:matrix.org".into(),
                name: Some("Squad Voice".into()),
                topic: None,
                room_type: Some(Some("org.matrix.msc3417.call".into())),
                encrypted: false,
                space_children: HashMap::new(),
                power_levels: None,
                create_event: None,
                state_events: vec![],
                timeline_events: vec![],
                timeline_prev_batch: None,
                display_names: HashMap::new(),
                joined_users: vec!["@bob:matrix.org".into()],
                left_users: vec![],
                call_members_updates: HashMap::new(),
                typing_users: None,
                unread_count: None,
                highlight_count: None,
                mention_alerts: vec![],
            }],
            friends: Default::default(),
            temporary: Default::default(),
            invited_rooms: vec![],
            left_rooms: vec![],
        });
        s.open_matrix_chat(cx);
        s.join_matrix_voice("!voice:matrix.org".into(), cx);
        s.start_or_stop_matrix_screen_share(cx);
        stage().push_bgra(4, 4, vec![0x88; 4 * 4 * 4]);
    });
    cx.run_until_parked();

    assert!(cx.debug_bounds("matrix-titlebar-call-indicator").is_some());
    assert!(cx.debug_bounds("matrix-stage-video-viewport").is_some());
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert_eq!(s.community.call.voice_phase, VoicePhase::Connected);
        assert_eq!(s.community.sharing.screen_share, ScreenSharePhase::Live);
        assert!(s.community.sharing.stage_image.is_some());
        assert!(s.community.sharing.video_viewport_bounds.get().is_some());
    });

    // Everyone sees who has the microphone off.
    let alice_muted = "matrix-muted-@alice:matrix.org";
    for muted in [false, true] {
        view.update(cx, |s, cx| {
            let alice = "@alice:matrix.org".to_string();
            let room = s.community.channels.rooms.get_mut("!voice:matrix.org").unwrap();
            room.call_members = vec![peligames_desktop::matrix::CallMemberEntry {
                state_key: alice.clone(),
                user_id: alice.clone(),
                device_id: "PC".into(),
                expires_at_ms: i64::MAX,
            }];
            s.community.call.muted = muted.then_some(alice).into_iter().collect();
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(cx.debug_bounds(alice_muted).is_some(), muted);
    }

    let crt_bounds = cx.debug_bounds("matrix-crt-screen").unwrap();
    view.update(cx, |s, cx| {
        s.community.sharing.call_fullscreen = true;
        cx.notify();
    });
    cx.run_until_parked();
    let full_bounds = cx.debug_bounds("matrix-call-fullscreen-overlay").unwrap();
    assert!(full_bounds.size.width > crt_bounds.size.width);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.update(|_, cx| assert!(!view.read(cx).community.sharing.call_fullscreen));

    view.update(cx, |s, cx| {
        s.navigate(Route::Library, cx);
    });
    cx.run_until_parked();
    // The floating stream follows the mouse, and stays where the button was released.
    let dock = cx.debug_bounds("matrix-stream-dock").unwrap();
    let grip = cx.debug_bounds("matrix-dock-drag-header").unwrap().origin + point(px(40.), px(15.));
    cx.simulate_mouse_down(grip, MouseButton::Left, Modifiers::default());
    for step in [point(px(-4.), px(-3.)), point(px(-60.), px(-40.))] {
        cx.simulate_mouse_move(grip + step, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        let moved = cx.debug_bounds("matrix-stream-dock").unwrap();
        assert_eq!(moved.origin, dock.origin + step);
    }
    let held = grip + point(px(-60.), px(-40.));
    cx.simulate_mouse_up(held, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(held + point(px(-30.), px(-30.)), None, Modifiers::default());
    cx.run_until_parked();
    let left = cx.debug_bounds("matrix-stream-dock").unwrap();
    assert_eq!(left.origin, dock.origin + point(px(-60.), px(-40.)));

    // The picture also moves it, without opening the call.
    let picture = cx.debug_bounds("matrix-dock-video").unwrap().center();
    cx.simulate_mouse_down(picture, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    let held = picture + point(px(30.), px(20.));
    cx.simulate_mouse_move(held, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_mouse_up(held, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    let back = cx.debug_bounds("matrix-stream-dock").unwrap();
    assert_eq!(back.origin, left.origin + point(px(30.), px(20.)));
    cx.update(|_, cx| assert_eq!(view.read(cx).route, Route::Library));

    let mic_btn = cx.debug_bounds("matrix-indicator-mic").unwrap();
    cx.simulate_click(mic_btn.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| assert!(!view.read(cx).preferences.matrix.muted));

    let deafen_btn = cx.debug_bounds("matrix-indicator-deafen").unwrap();
    cx.simulate_click(deafen_btn.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).preferences.matrix.deafened));

    let leave_btn = cx.debug_bounds("matrix-indicator-leave").unwrap();
    cx.simulate_click(leave_btn.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert_eq!(s.community.call.voice_phase, VoicePhase::Idle);
    });
    assert!(cx.debug_bounds("matrix-titlebar-call-indicator").is_none());
    assert!(cx.debug_bounds("matrix-stream-dock").is_none());

    stage().reset();
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn matrix_domain_lifecycle_room_switch_unread_logout_and_shutdown_ui(cx: &mut TestAppContext) {
    use crate::screens::community::{call::VoicePhase, sharing::ScreenSharePhase};
    use peligames_desktop::{
        connections::Service,
        matrix::{ChatMessage, ROOM, RoomSyncDelta, SyncResult, TimelineItem},
    };
    use std::collections::{BTreeMap, HashMap};

    let root = std::env::temp_dir().join(format!(
        "peligames-matrix-lifecycle-ui-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let config = root.join("config");
    let home = root.join("home");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::create_dir_all(&home).unwrap();

    let host = peligames_desktop::DesktopServices::open(config).unwrap();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host.clone(), home, w, cx));
    cx.update(|w, _| w.activate_window());

    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        s.connections.loaded = true;
        // 1. Simulate login connection transition
        s.connections.cards[Service::Matrix.index()].connected = true;
        s.connections.cards[Service::Matrix.index()].name = Some("@bob:matrix.org".into());
        s.on_matrix_connection_changed(cx);
        assert_eq!(
            s.community.session.user_id.as_deref(),
            Some("@bob:matrix.org")
        );

        // 2. Sync two rooms: ROOM (selected) and !chat2:matrix.org with unread > 0
        s.community.apply_sync_result(SyncResult {
            next_batch: "s1".into(),
            filter_id: Some("f1".into()),
            me: "@bob:matrix.org".into(),
            presence: HashMap::new(),
            ignored_users: Some(vec![]),
            joined: vec![
                RoomSyncDelta {
                    room_id: ROOM.into(),
                    name: Some("Pelicanux".into()),
                    topic: Some("Geral".into()),
                    room_type: Some(None),
                    encrypted: false,
                    space_children: HashMap::new(),
                    power_levels: None,
                    create_event: None,
                    state_events: vec![],
                    timeline_events: vec![TimelineItem::Message(ChatMessage {
                        id: "$m1".into(),
                        sender: "@alice:matrix.org".into(),
                        ts: 1_700_000_000_000,
                        msgtype: "m.text".into(),
                        body: "Bem-vindo".into(),
                        edited: false,
                        reply_to: None,
                        url: None,
                        thumbnail_url: None,
                        mimetype: None,
                        filename: None,
                        size: None,
                        game: None,
                        more: vec![],
                        reactions: BTreeMap::new(),
                    })],
                    timeline_prev_batch: None,
                    display_names: HashMap::new(),
                    joined_users: vec!["@bob:matrix.org".into()],
                    left_users: vec![],
                    call_members_updates: HashMap::new(),
                    typing_users: None,
                    unread_count: Some(0),
                    highlight_count: None,
                    mention_alerts: vec![],
                },
                RoomSyncDelta {
                    room_id: "!chat2:matrix.org".into(),
                    name: Some("Retro".into()),
                    topic: None,
                    room_type: Some(None),
                    encrypted: false,
                    space_children: HashMap::new(),
                    power_levels: None,
                    create_event: None,
                    state_events: vec![],
                    timeline_events: vec![TimelineItem::Message(ChatMessage {
                        id: "$m2".into(),
                        sender: "@alice:matrix.org".into(),
                        ts: 1_700_000_001_000,
                        msgtype: "m.text".into(),
                        body: "Nova msg".into(),
                        edited: false,
                        reply_to: None,
                        url: None,
                        thumbnail_url: None,
                        mimetype: None,
                        filename: None,
                        size: None,
                        game: None,
                        more: vec![],
                        reactions: BTreeMap::new(),
                    })],
                    timeline_prev_batch: None,
                    display_names: HashMap::new(),
                    joined_users: vec!["@bob:matrix.org".into()],
                    left_users: vec![],
                    call_members_updates: HashMap::new(),
                    typing_users: None,
                    unread_count: Some(3),
                    highlight_count: None,
                    mention_alerts: vec![],
                },
                RoomSyncDelta {
                    room_id: "!voice:matrix.org".into(),
                    name: Some("Voz".into()),
                    topic: None,
                    room_type: Some(Some("org.matrix.msc3417.call".into())),
                    encrypted: false,
                    space_children: HashMap::new(),
                    power_levels: None,
                    create_event: None,
                    state_events: vec![],
                    timeline_events: vec![],
                    timeline_prev_batch: None,
                    display_names: HashMap::new(),
                    joined_users: vec!["@bob:matrix.org".into()],
                    left_users: vec![],
                    call_members_updates: HashMap::new(),
                    typing_users: None,
                    unread_count: None,
                    highlight_count: None,
                    mention_alerts: vec![],
                },
            ],
            friends: Default::default(),
            temporary: Default::default(),
            invited_rooms: vec![],
            left_rooms: vec![],
        });
        assert_eq!(s.community.channels.rooms["!chat2:matrix.org"].unread, 3);

        // Set transient reply state and switch room -> reply clears and unread becomes 0
        s.community.chat.reply_to = Some(s.community.channels.rooms[ROOM].messages[0].clone());
        s.select_matrix_room("!chat2:matrix.org".into(), cx);
        assert_eq!(s.community.channels.selected_room, "!chat2:matrix.org");
        assert!(s.community.chat.reply_to.is_none());
        assert_eq!(s.community.channels.rooms["!chat2:matrix.org"].unread, 0);

        // 3. Join voice and start screen sharing, then logout
        s.join_matrix_voice("!voice:matrix.org".into(), cx);
        s.start_or_stop_matrix_screen_share(cx);
        assert_eq!(s.community.call.voice_phase, VoicePhase::Connected);
        assert_eq!(s.community.sharing.screen_share, ScreenSharePhase::Live);

        // Logout clears session, channels, call, sharing, and tasks
        s.connections.cards[Service::Matrix.index()].connected = false;
        s.connections.cards[Service::Matrix.index()].name = None;
        s.on_matrix_connection_changed(cx);
        assert!(s.community.session.user_id.is_none());
        assert!(s.community.channels.rooms.is_empty());
        assert_eq!(s.community.call.voice_phase, VoicePhase::Idle);
        assert_eq!(s.community.sharing.screen_share, ScreenSharePhase::Off);
        assert!(s.community.session.sync_task.is_none());

        // Explicit shutdown cleanup
        let mut retired = std::mem::take(&mut s.retired_images);
        s.community.shutdown(&mut retired);
        s.retired_images = retired;
        assert!(s.community.call.call_leave_task.is_none());
    });
    cx.run_until_parked();

    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn matrix_voice_switch_and_popover_toggle_ui(cx: &mut TestAppContext) {
    use crate::screens::community::call::VoicePhase;
    use peligames_desktop::{
        connections::Service,
        matrix::{ROOM, RoomSyncDelta, SyncResult},
    };
    use std::collections::HashMap;

    let root =
        std::env::temp_dir().join(format!("peligames-matrix-switch-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let config = root.join("config");
    let home = root.join("home");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::create_dir_all(&home).unwrap();

    let host = peligames_desktop::DesktopServices::open(config).unwrap();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host.clone(), home, w, cx));
    cx.update(|w, _| w.activate_window());

    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        s.connections.loaded = true;
        s.connections.cards[Service::Matrix.index()].connected = true;
        s.connections.cards[Service::Matrix.index()].name = Some("@bob:matrix.org".into());
        s.community.apply_sync_result(SyncResult {
            me: "@bob:matrix.org".into(),
            next_batch: "s1".into(),
            filter_id: None,
            ignored_users: None,
            presence: HashMap::new(),
            joined: vec![
                RoomSyncDelta {
                    room_id: ROOM.into(),
                    name: Some("PeliGames".into()),
                    topic: None,
                    room_type: Some(Some("m.space".into())),
                    encrypted: false,
                    space_children: HashMap::from([
                        ("!v1:matrix.org".into(), Some("0".into())),
                        ("!v2:matrix.org".into(), Some("1".into())),
                    ]),
                    power_levels: None,
                    create_event: None,
                    state_events: vec![],
                    timeline_events: vec![],
                    timeline_prev_batch: None,
                    display_names: HashMap::new(),
                    joined_users: vec!["@bob:matrix.org".into()],
                    left_users: vec![],
                    call_members_updates: HashMap::new(),
                    typing_users: None,
                    unread_count: None,
                    highlight_count: None,
                    mention_alerts: vec![],
                },
                RoomSyncDelta {
                    room_id: "!v1:matrix.org".into(),
                    name: Some("Voz 1".into()),
                    topic: None,
                    room_type: Some(Some("org.matrix.msc3417.call".into())),
                    encrypted: false,
                    space_children: HashMap::new(),
                    power_levels: None,
                    create_event: None,
                    state_events: vec![],
                    timeline_events: vec![],
                    timeline_prev_batch: None,
                    display_names: HashMap::new(),
                    joined_users: vec!["@bob:matrix.org".into()],
                    left_users: vec![],
                    call_members_updates: HashMap::new(),
                    typing_users: None,
                    unread_count: None,
                    highlight_count: None,
                    mention_alerts: vec![],
                },
                RoomSyncDelta {
                    room_id: "!v2:matrix.org".into(),
                    name: Some("Voz 2".into()),
                    topic: None,
                    room_type: Some(Some("org.matrix.msc3417.call".into())),
                    encrypted: false,
                    space_children: HashMap::new(),
                    power_levels: None,
                    create_event: None,
                    state_events: vec![],
                    timeline_events: vec![],
                    timeline_prev_batch: None,
                    display_names: HashMap::new(),
                    joined_users: vec!["@bob:matrix.org".into()],
                    left_users: vec![],
                    call_members_updates: HashMap::new(),
                    typing_users: None,
                    unread_count: None,
                    highlight_count: None,
                    mention_alerts: vec![],
                },
            ],
            friends: Default::default(),
            temporary: Default::default(),
            invited_rooms: vec![],
            left_rooms: vec![],
        });
        s.open_matrix_chat(cx);
    });
    cx.run_until_parked();

    // Toggling presence, noise, and emoji popovers opens on 1st click and closes on 2nd click
    for (selector, check_open) in [
        (
            "matrix-presence-btn",
            (|s: &Shell| s.community.session.presence_menu_open) as fn(&Shell) -> bool,
        ),
        ("matrix-noise-select", |s: &Shell| {
            s.community.call.noise_menu_open
        }),
        ("matrix-emoji-btn", |s: &Shell| s.community.chat.emoji_open),
    ] {
        let bounds = cx.debug_bounds(selector).unwrap();
        cx.simulate_click(bounds.center(), Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| assert!(check_open(view.read(cx)), "{selector} should open"));
        cx.simulate_click(bounds.center(), Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| assert!(!check_open(view.read(cx)), "{selector} should close"));
    }

    // Join voice room 1, verify dock screen share button toggles, and switch directly to voice room 2
    view.update(cx, |s, cx| s.join_matrix_voice("!v1:matrix.org".into(), cx));
    cx.run_until_parked();
    let dock_share = cx.debug_bounds("matrix-dock-share").unwrap();
    cx.simulate_click(dock_share.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).community.sharing.dock_share_popover_open));
    cx.simulate_click(dock_share.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| assert!(!view.read(cx).community.sharing.dock_share_popover_open));

    view.update(cx, |s, cx| s.join_matrix_voice("!v2:matrix.org".into(), cx));
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert_eq!(s.community.call.voice_phase, VoicePhase::Connected);
        assert_eq!(
            s.community.call.voice_room.as_deref(),
            Some("!v2:matrix.org")
        );
        assert_eq!(s.community.channels.selected_room, "!v2:matrix.org");
    });
    assert!(cx.debug_bounds("matrix-dock-share").is_some());

    let _ = std::fs::remove_dir_all(&root);
}
