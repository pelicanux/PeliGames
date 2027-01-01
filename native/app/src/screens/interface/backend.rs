//! Typed preference writes and read-only OpenRGB polling, outside the UI thread.
use super::*;
use crate::{theme_effects::Reaction, widgets::input::TextInput};
use peligames_desktop::achievements::Deed;
use peligames_desktop::full_screen::Background;
use peligames_desktop::{
    interface::{
        Accent, Appearance, InterfaceTheme, LaunchEffect, Preferences as InterfacePreferences,
    },
    openrgb::{Connection, Device},
};
#[derive(Clone, Copy, PartialEq)]
pub enum RGBMenu {
    Device,
    Zone,
}
pub struct Runtime {
    pub sliders: super::slider::Sliders,
    pub pickers: super::picker::Pickers,
    pub picture: super::scenery::Picture,
    pub connection: Connection,
    pub devices: Vec<Device>,
    pub color: Option<[u8; 3]>,
    pub status: &'static str,
    pub error: Option<String>,
    pub busy: bool,
    pub menu: Option<RGBMenu>,
    pub port: Entity<TextInput>,
    pub task: Option<Task<()>>,
}
impl Runtime {
    pub fn new(cx: &mut App) -> Self {
        Self {
            sliders: super::slider::Sliders::new(cx),
            pickers: super::picker::Pickers::new(cx),
            picture: Default::default(),
            connection: Connection::default(),
            devices: vec![],
            color: None,
            status: "off",
            error: None,
            busy: false,
            menu: None,
            port: cx.new(|cx| {
                let mut input = TextInput::new("6742", cx);
                input.compact_chrome = true;
                input.compact_font_size = 13.;
                input
            }),
            task: None,
        }
    }
}
impl Shell {
    pub(super) fn update_interface(
        &mut self,
        change: impl FnOnce(&mut InterfacePreferences),
        cx: &mut Context<Self>,
    ) {
        let mut next = self.preferences.clone();
        change(&mut next.interface);
        if let Err(error) = self.services.save_preferences(&next) {
            self.message = Some(error);
            cx.notify();
            return;
        }
        let looks = |p: &InterfacePreferences| {
            (p.theme, p.accent, p.own_color(), p.appearance, p.background.kind)
        };
        if looks(&next.interface) != looks(&self.preferences.interface) {
            self.achieve(Deed::ChangeLook, cx);
        }
        let rgb_changed = next.interface.openrgb != self.preferences.interface.openrgb;
        self.preferences = next;
        self.apply_interface_palette(cx);
        if rgb_changed {
            self.start_openrgb(cx);
        }
        cx.notify();
    }
    /// The saved exclusive theme needs a verified benefit. Until the saved benefit is read at
    /// startup, the choice is kept, so members never see the standard theme flash.
    pub(crate) fn active_theme(&self) -> InterfaceTheme {
        let allowed = self.discord_entitled() || !self.connections.benefits_checked;
        self.preferences.interface.effective_theme(allowed)
    }
    pub fn apply_interface_palette(&mut self, cx: &mut Context<Self>) {
        let previous = palette(cx);
        let colors = crate::widgets::theme::apply(
            &self.preferences,
            self.active_theme(),
            self.interface_runtime.color,
            cx,
        );
        if previous.accent != colors.accent
            || previous.light != colors.light
            || previous.background != colors.background
            || previous.theme != colors.theme
        {
            let old = std::mem::replace(
                &mut self.workspace_background,
                crate::widgets::background::standard(colors),
            );
            self.retired_images.push(old);
        }
        cx.notify();
    }
    /// Only the standard theme lets the user choose colors and the light mode.
    pub(super) fn palette_locked(&self, cx: &App) -> bool {
        self.active_theme() != InterfaceTheme::Standard || self.theme_transitioning(cx)
    }
    pub(super) fn choose_appearance(&mut self, appearance: Appearance, cx: &mut Context<Self>) {
        if self.palette_locked(cx) {
            return;
        }
        self.update_interface(|p| p.appearance = appearance, cx);
    }
    pub(crate) fn choose_accent(&mut self, accent: Accent, cx: &mut Context<Self>) {
        if self.palette_locked(cx) || self.preferences.interface.openrgb.enabled {
            return;
        }
        let change = |p: &mut InterfacePreferences| {
            p.accent = accent;
            p.own_accent.on = false;
            p.background.accent = None;
        };
        self.update_interface(change, cx);
    }
    /// Uses the color of the person, which is the last one that was chosen in the palette.
    pub(crate) fn choose_own_accent(&mut self, cx: &mut Context<Self>) {
        if self.palette_locked(cx) || self.preferences.interface.openrgb.enabled {
            return;
        }
        let change = |p: &mut InterfacePreferences| {
            p.own_accent.on = true;
            p.background.accent = None;
        };
        self.update_interface(change, cx);
    }
    pub(super) fn background_color(&self) -> u32 {
        let interface = &self.preferences.interface;
        interface.background_color(interface.appearance)
    }
    pub(crate) fn choose_theme(
        &mut self,
        theme: InterfaceTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let allowed = theme == InterfaceTheme::Standard || self.discord_entitled();
        if !allowed || theme == self.active_theme() || self.theme_transitioning(cx) {
            return;
        }
        let previous = if self.preferences.reduce_motion {
            None
        } else {
            window.capture()
        };
        // A theme with a scenery of its own shows it in the full screen too.
        let background = &mut self.preferences.full_screen.background;
        if *background != Background::Picture {
            *background = match theme {
                InterfaceTheme::Standard => Background::Game,
                _ => Background::Theme,
            };
        }
        self.update_interface(|p| p.theme = theme, cx);
        if let Some(previous) = previous.filter(|_| self.active_theme() == theme) {
            self.theme_effects
                .update(cx, |effects, cx| effects.begin_reveal(previous, cx));
        }
    }
    pub(super) fn theme_transitioning(&self, cx: &App) -> bool {
        self.theme_effects.read(cx).transitioning()
    }
    pub(super) fn choose_launch_effect(&mut self, effect: LaunchEffect, cx: &mut Context<Self>) {
        if !effect.free() && !self.discord_entitled() {
            return;
        }
        self.update_interface(|p| p.launch_effect = effect, cx);
    }
    pub(crate) fn neon_wave_reaction(&self) -> Reaction {
        let interface = &self.preferences.interface;
        Reaction {
            preferences: interface.neon_wave.clone(),
            lights: self
                .interface_runtime
                .color
                .filter(|_| interface.openrgb.enabled),
        }
    }
    pub(crate) fn save_rgb_port(&mut self, cx: &mut Context<Self>) {
        let value = self.interface_runtime.port.read(cx).content.parse::<u16>();
        match value {
            Ok(port) if port > 0 => {
                self.interface_runtime.error = None;
                self.update_interface(|p| p.openrgb.port = port, cx);
            }
            _ => {
                self.interface_runtime.error = Some(
                    self.i18n
                        .section("ui-openrgb-preferences", "use_a_port_from_1_to_65535"),
                );
                cx.notify();
            }
        }
    }
    pub fn start_openrgb(&mut self, cx: &mut Context<Self>) {
        self.interface_runtime.task = None;
        self.interface_runtime.devices.clear();
        self.interface_runtime.color = None;
        self.interface_runtime.error = None;
        self.interface_runtime.busy = false;
        self.apply_interface_palette(cx);
        if !self.preferences.interface.openrgb.enabled {
            self.interface_runtime.status = "off";
            let connection = self.interface_runtime.connection.clone();
            cx.background_executor()
                .spawn(async move { connection.disconnect() })
                .detach();
            return;
        }
        self.interface_runtime.status = "connecting";
        self.interface_runtime.task = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok((preferences, connection)) = this.update(cx, |s, cx| {
                    s.interface_runtime.busy = true;
                    cx.notify();
                    (
                        s.preferences.interface.openrgb.clone(),
                        s.interface_runtime.connection.clone(),
                    )
                }) else {
                    break;
                };
                if !preferences.enabled {
                    break;
                }
                let result = cx
                    .background_executor()
                    .spawn(async move { connection.read(preferences.port) })
                    .await;
                let Ok(delay) = this.update(cx, |s, cx| {
                    let current = s.preferences.interface.openrgb.clone();
                    if current != preferences {
                        return 1000;
                    }
                    s.interface_runtime.busy = false;
                    match result {
                        Ok(devices) => {
                            if current.device.is_empty() {
                                if let Some(first) = devices.first() {
                                    let mut next = s.preferences.clone();
                                    next.interface.openrgb.device = first.key.clone();
                                    match s.services.save_preferences(&next) {
                                        Ok(()) => s.preferences = next,
                                        Err(e) => s.message = Some(e),
                                    }
                                }
                            }
                            let config = &s.preferences.interface.openrgb;
                            let device = devices.iter().find(|d| d.key == config.device);
                            let color = if config.zone >= 0 {
                                device
                                    .and_then(|d| d.zones.get(config.zone as usize))
                                    .and_then(|z| z.color)
                            } else {
                                device.and_then(|d| d.color)
                            };
                            s.interface_runtime.error = if devices.is_empty() {
                                Some("Nenhum dispositivo RGB encontrado.".into())
                            } else if device.is_none() {
                                Some("Dispositivo selecionado indisponível.".into())
                            } else if color.is_none() {
                                Some("A zona selecionada não informou uma cor.".into())
                            } else {
                                None
                            };
                            s.interface_runtime.color = color;
                            s.interface_runtime.devices = devices;
                            s.interface_runtime.status = "connected";
                        }
                        Err(e) => {
                            s.interface_runtime.devices.clear();
                            s.interface_runtime.color = None;
                            s.interface_runtime.error = Some(e);
                            s.interface_runtime.status = "disconnected";
                        }
                    }
                    s.apply_interface_palette(cx);
                    cx.notify();
                    if s.interface_runtime.status == "disconnected" {
                        5000
                    } else {
                        1000
                    }
                }) else {
                    break;
                };
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(delay))
                    .await;
            }
        }));
        cx.notify();
    }
}
