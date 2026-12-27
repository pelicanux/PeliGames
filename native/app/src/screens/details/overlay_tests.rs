//! The overlay panel tells whether the game supports it and what happened the last time.
use super::tests::fixture;
use crate::state::Shell;
use gpui::{AppContext as _, Modifiers, TestAppContext, VisualTestContext, px, size};
use peligames_desktop::{details_settings::LaunchWrapper, game_overlay::Unavailable};

struct Cleanup(std::path::PathBuf);
impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("missing {selector}"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
fn overlay_panel_checks_the_game_and_explains_its_last_launch(cx: &mut TestAppContext) {
    let (root, host) = fixture("overlay-panel");
    let _cleanup = Cleanup(root.clone());
    let executable = root.join("game/Game.exe");
    let logs = root.join("config/logs/overlay");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(
        logs.join("000000000100-1.log"),
        format!(
            "cmd\t{}\nrunner\tRunner: camada Vulkan e entrada preparadas.\nGame.exe\tEntrada do jogo reconhecida; atalho do overlay disponível com o jogo em foco.\n",
            executable.canonicalize().unwrap().display()
        ),
    )
    .unwrap();
    let (view, cx) =
        cx.add_window_view(|w, cx| Shell::new(host.clone(), root.join("home"), w, cx));
    let sources = cx.update(|_, cx| view.read(cx).library_sources.clone());
    let saved = |host: &peligames_desktop::DesktopServices| {
        host.game_advanced_settings(&sources, &host.library().unwrap()[0])
            .unwrap()
            .overlay_enabled
    };
    view.update(cx, |s, cx| {
        s.preferences.reduce_motion = true;
        s.library_runtime.loaded = true;
        cx.notify();
    });
    cx.simulate_resize(size(px(1280.), px(1000.)));
    cx.run_until_parked();
    click(cx, "library-cover-0");
    click(cx, "details-home-Options");
    click(cx, "options-category-overlay");

    // The history only matters while the overlay is on.
    assert!(cx.debug_bounds("overlay-last-session").is_none());
    click(cx, "overlay-enabled");
    assert_eq!(saved(&host), Some(true));
    assert!(cx.debug_bounds("overlay-last-session").is_some());
    assert!(cx.debug_bounds("overlay-steps").is_none());
    click(cx, "overlay-steps-toggle");
    assert!(cx.debug_bounds("overlay-steps").is_some());

    // An executable that Linux cannot draw through this overlay: it can be turned off, not on.
    let mut bytes = std::fs::read(&executable).unwrap();
    bytes[132..134].copy_from_slice(&0xffffu16.to_le_bytes());
    std::fs::write(&executable, bytes).unwrap();
    click(cx, "options-category-game");
    click(cx, "options-category-overlay");
    cx.update(|_, cx| {
        let overlay = &view.read(cx).details_runtime.settings.overlay;
        assert_eq!(overlay.unavailable(), Some(Unavailable::UnknownArchitecture));
    });
    click(cx, "overlay-enabled");
    assert_eq!(saved(&host), Some(false));
    click(cx, "overlay-enabled");
    assert_eq!(saved(&host), Some(false));

    // An empty or invalid limit is explained in the language in use.
    view.update(cx, |s, cx| {
        for (language, reason) in [
            ("en", "Enter a background FPS between 1 and 1000."),
            ("pt-BR", "Informe FPS sem foco entre 1 e 1000."),
        ] {
            s.i18n = crate::i18n::Translations::new(language);
            s.commit_bg_fps_input(cx);
            assert_eq!(s.details_runtime.settings.error.as_deref(), Some(reason));
        }
    });
}

#[gpui::test]
fn flatpak_steam_explains_the_sandbox_and_blocks_the_unfocused_limit(cx: &mut TestAppContext) {
    let (root, host) = fixture("overlay-flatpak");
    let _cleanup = Cleanup(root.clone());
    let steam = root.join("home/.var/app/com.valvesoftware.Steam/.local/share/Steam");
    std::fs::create_dir_all(steam.join("config")).unwrap();
    std::fs::write(steam.join("config/config.vdf"), "").unwrap();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
    view.update(cx, |s, cx| {
        s.preferences.reduce_motion = true;
        s.library_runtime.loaded = true;
        cx.notify();
    });
    cx.simulate_resize(size(px(1280.), px(1000.)));
    cx.run_until_parked();
    click(cx, "library-cover-0");
    click(cx, "details-home-Options");
    click(cx, "options-category-overlay");
    view.update(cx, |s, cx| {
        let game = s.details_runtime.selected.as_mut().unwrap();
        game.info.launcher = "Steam".into();
        game.info.app_id = Some("42".into());
        game.external_id = Some("Steam:flatpak:42".into());
        game.flatpak = true;
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let shell = view.read(cx);
        let overlay = &shell.details_runtime.settings.overlay;
        assert!(overlay.can_turn_on());
        assert!(!overlay.limiter_supported());
        assert!(shell.overlay_support_text().ends_with("sandbox."));
    });
    view.update(cx, |s, cx| {
        s.details_runtime.settings.draft.overlay_enabled = Some(true);
        cx.notify();
    });
    cx.run_until_parked();
    click(cx, "overlay-bg-fps-switch");
    cx.update(|_, cx| {
        let settings = &view.read(cx).details_runtime.settings;
        let draft = &settings.draft;
        assert_eq!((draft.overlay_enabled, draft.background_fps), (Some(true), None));
        // The switch itself is blocked: nothing was tried and refused.
        assert_eq!(settings.error, None);
    });
}

#[gpui::test]
fn the_choice_of_an_older_version_shows_as_on_and_turns_off_in_one_click(cx: &mut TestAppContext) {
    let (root, host) = fixture("overlay-inherited");
    let _cleanup = Cleanup(root.clone());
    let script = root.join("config/components/FrameGeneration/profiles/old.sh");
    std::fs::create_dir_all(script.parent().unwrap()).unwrap();
    std::fs::write(
        script.with_extension("json"),
        r#"{"backend":"example","enabled":true,"overlay_enabled":true}"#,
    )
    .unwrap();
    let (view, cx) =
        cx.add_window_view(|w, cx| Shell::new(host.clone(), root.join("home"), w, cx));
    view.update(cx, |s, cx| {
        s.preferences.reduce_motion = true;
        s.library_runtime.loaded = true;
        cx.notify();
    });
    cx.simulate_resize(size(px(1280.), px(1000.)));
    cx.run_until_parked();
    click(cx, "library-cover-0");
    view.update(cx, |s, cx| {
        let mut next = s.details_runtime.settings.draft.clone();
        next.wrappers.push(LaunchWrapper {
            program: script.to_string_lossy().into_owned(),
            arguments: String::new(),
            enabled: true,
        });
        s.commit_details_advanced(next, None, cx);
    });
    cx.run_until_parked();
    click(cx, "details-home-Options");
    click(cx, "options-category-overlay");
    cx.update(|_, cx| {
        let settings = &view.read(cx).details_runtime.settings;
        assert_eq!(settings.draft.overlay_enabled, None);
        assert!(settings.overlay.turned_on(&settings.draft));
    });
    click(cx, "overlay-enabled");
    cx.update(|_, cx| {
        let settings = &view.read(cx).details_runtime.settings;
        assert_eq!(settings.draft.overlay_enabled, Some(false));
        assert!(!settings.overlay.turned_on(&settings.draft));
    });
}
