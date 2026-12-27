//! Layers and lock of the exclusive themes in the real window, with a private profile.
use super::Audio;
use crate::{
    navigation::{Route, SettingsPage},
    screens::interface::InterfaceTab,
    state::Shell,
    widgets::palette,
};
use gpui::{Entity, Modifiers, RenderImage, TestAppContext, VisualTestContext, px, size};
use peligames_desktop::{
    DesktopServices,
    connections::Service,
    interface::{Accent, InterfaceTheme},
};
use std::{path::PathBuf, sync::Arc};

struct Profile(PathBuf);
impl Profile {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("peligames-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("config")).unwrap();
        std::fs::create_dir_all(root.join("home")).unwrap();
        Self(root)
    }
    fn services(&self) -> DesktopServices {
        DesktopServices::open(self.0.join("config")).unwrap()
    }
    fn open<'a>(
        &self,
        services: &DesktopServices,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
        let (services, home) = (services.clone(), self.0.join("home"));
        let (view, cx) = cx.add_window_view(|window, cx| Shell::new(services, home, window, cx));
        cx.update(|window, _| window.activate_window());
        view.update(cx, |shell, cx| {
            shell.settings_page = SettingsPage::Interface;
            shell.interface_tab = InterfaceTab::Themes;
            shell.navigate(Route::Settings, cx);
        });
        cx.run_until_parked();
        (view, cx)
    }
}
impl Drop for Profile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The session state left by a verified benefit, as in the other benefit tests.
fn grant(view: &Entity<Shell>, cx: &mut VisualTestContext) {
    view.update(cx, |shell, cx| {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let card = &mut shell.connections.cards[Service::Discord.index()];
        card.connected = true;
        card.benefit = Some("youtube".into());
        card.expires = Some(now + 600_000);
        shell.apply_interface_palette(cx);
    });
    cx.run_until_parked();
}

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(selector).unwrap();
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

fn still_image() -> Arc<RenderImage> {
    let image = image::RgbaImage::from_pixel(8, 8, image::Rgba([10, 20, 30, 255]));
    Arc::new(RenderImage::new([image::Frame::new(image)]))
}

#[gpui::test]
fn hackerman_adds_its_layers_and_standard_removes_them(cx: &mut TestAppContext) {
    let profile = Profile::new("hackerman-layers");
    let services = profile.services();
    let (view, cx) = profile.open(&services, cx);
    grant(&view, cx);
    let layers = ["theme-background", "hackerman-crt", "hackerman-scanlines"];
    for layer in layers {
        assert!(cx.debug_bounds(layer).is_none(), "{layer} in the standard theme");
    }

    click("interface-theme-hackerman", cx);
    for layer in layers {
        assert!(cx.debug_bounds(layer).is_some(), "{layer} is missing");
    }
    assert!(cx.debug_bounds("hackerman-palette-note").is_some());

    // The community terminal draws its own scanlines.
    view.update(cx, |shell, cx| shell.navigate(Route::Community, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("hackerman-crt").is_some());
    assert!(cx.debug_bounds("hackerman-scanlines").is_none());

    view.update(cx, |shell, cx| shell.navigate(Route::Settings, cx));
    cx.run_until_parked();
    click("interface-theme-standard", cx);
    for layer in layers {
        assert!(cx.debug_bounds(layer).is_none(), "{layer} stayed after Hackerman");
    }
}

#[gpui::test]
fn exclusive_palette_locks_colors_and_keeps_the_previous_choice(cx: &mut TestAppContext) {
    let profile = Profile::new("exclusive-palette");
    let services = profile.services();
    let (view, cx) = profile.open(&services, cx);
    grant(&view, cx);
    click("interface-tab-appearance", cx);
    assert!(cx.debug_bounds("interface-palette-note").is_none());
    click("interface-accent-green", cx);
    click("interface-mode-light", cx);

    click("interface-tab-themes", cx);
    click("interface-theme-hackerman", cx);
    click("interface-tab-appearance", cx);
    assert!(cx.debug_bounds("interface-palette-note").is_some());
    click("interface-accent-red", cx);
    click("interface-mode-dark", cx);
    let saved = services.preferences().unwrap().interface;
    assert_eq!(saved.accent, Accent::Green);
    assert_eq!(saved.appearance, peligames_desktop::interface::Appearance::Light);

    click("interface-tab-themes", cx);
    click("interface-theme-standard", cx);
    cx.update(|_, cx| assert!(palette(cx).light));
}

#[gpui::test]
fn saved_exclusive_theme_needs_a_verified_benefit(cx: &mut TestAppContext) {
    let profile = Profile::new("saved-exclusive-theme");
    let services = profile.services();
    let mut preferences = services.preferences().unwrap();
    preferences.interface.theme = InterfaceTheme::Hackerman;
    services.save_preferences(&preferences).unwrap();
    let (view, cx) = profile.open(&services, cx);

    // The saved benefit was read and is not valid: standard theme, with the choice preserved.
    let theme = |cx: &mut VisualTestContext| cx.update(|_, cx| palette(cx).theme);
    assert_eq!(theme(cx), InterfaceTheme::Standard);
    assert!(cx.debug_bounds("hackerman-crt").is_none());
    let saved = services.preferences().unwrap().interface.theme;
    assert_eq!(saved, InterfaceTheme::Hackerman);

    // While the saved benefit is still being read, the choice is respected.
    view.update(cx, |shell, _| {
        shell.connections.benefits_checked = false;
        assert_eq!(shell.active_theme(), InterfaceTheme::Hackerman);
        shell.connections.benefits_checked = true;
        assert_eq!(shell.active_theme(), InterfaceTheme::Standard);
    });
    grant(&view, cx);
    assert_eq!(theme(cx), InterfaceTheme::Hackerman);
}

#[gpui::test]
fn nothing_can_be_chosen_while_the_theme_is_revealed(cx: &mut TestAppContext) {
    let profile = Profile::new("theme-reveal");
    let services = profile.services();
    let (view, cx) = profile.open(&services, cx);
    grant(&view, cx);
    click("interface-theme-hackerman", cx);
    view.update(cx, |shell, cx| {
        shell
            .theme_effects
            .update(cx, |effects, cx| effects.begin_reveal(still_image(), cx));
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("theme-transition").is_some());
    assert!(cx.debug_bounds("theme-transition-status").is_some());
    click("interface-theme-neon-wave", cx);
    let saved = services.preferences().unwrap().interface.theme;
    assert_eq!(saved, InterfaceTheme::Hackerman);

    std::thread::sleep(super::reveal::DURATION);
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(cx.debug_bounds("theme-transition").is_none());
    click("interface-theme-neon-wave", cx);
    let saved = services.preferences().unwrap().interface.theme;
    assert_eq!(saved, InterfaceTheme::NeonWave);
}

#[gpui::test]
fn neon_wave_adds_its_background_and_saves_its_preferences(cx: &mut TestAppContext) {
    let profile = Profile::new("neon-wave-preferences");
    let services = profile.services();
    let (view, cx) = profile.open(&services, cx);
    grant(&view, cx);
    assert!(cx.debug_bounds("neon-wave-preferences").is_none());
    click("interface-theme-neon-wave", cx);
    assert!(cx.debug_bounds("theme-background").is_some());
    assert!(cx.debug_bounds("hackerman-crt").is_none());
    assert!(cx.debug_bounds("neon-wave-preferences").is_some());
    // Tests never open the audio output, so the connection stays pending.
    let audio = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| view.read(cx).theme_effects.read(cx).audio().clone())
    };
    assert_eq!(audio(cx), Audio::Connecting);

    // Pressing the mouse also focuses the slider, and releasing it saves the value.
    cx.simulate_resize(size(px(1200.), px(1600.)));
    cx.run_until_parked();
    let saved = || services.preferences().unwrap().interface.neon_wave;
    click("neon-wave-intensity", cx);
    assert!((50..=60).contains(&saved().intensity), "{:?}", saved());
    cx.simulate_keystrokes("home");
    assert_eq!(saved().intensity, 10);
    cx.simulate_keystrokes("left right");
    assert_eq!(saved().intensity, 11);
    click("neon-wave-reaction", cx);
    cx.simulate_keystrokes("end");
    assert_eq!(saved().reaction, 100);

    click("neon-wave-audio", cx);
    assert!(!saved().audio);
    assert_eq!(audio(cx), Audio::Off);
    click("neon-wave-audio", cx);
    view.update(cx, |shell, cx| {
        shell.preferences.reduce_motion = true;
        shell.apply_interface_palette(cx);
    });
    cx.run_until_parked();
    assert_eq!(audio(cx), Audio::Paused);
}
