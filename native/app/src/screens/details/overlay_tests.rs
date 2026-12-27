//! The overlay panel tells whether the game supports it and what happened the last time.
use super::tests::fixture;
use crate::state::Shell;
use gpui::{AppContext as _, Modifiers, TestAppContext, VisualTestContext, px, size};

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
        assert!(overlay.unavailable().unwrap().contains("arquitetura"));
    });
    click(cx, "overlay-enabled");
    assert_eq!(saved(&host), Some(false));
    click(cx, "overlay-enabled");
    assert_eq!(saved(&host), Some(false));
}
