//! Typed preference writes and read-only OpenRGB polling, outside the UI thread.
use super::*;
use crate::widgets::{
    input::TextInput,
    theme::{Palette, Theme},
};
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
    pub glass_bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    pub glass_focus: FocusHandle,
    pub glass_dragging: bool,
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
            glass_bounds: Default::default(),
            glass_focus: cx.focus_handle(),
            glass_dragging: false,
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
        let rgb_changed = next.interface.openrgb != self.preferences.interface.openrgb;
        self.preferences = next;
        self.apply_interface_palette(cx);
        if rgb_changed {
            self.start_openrgb(cx);
        }
        cx.notify();
    }
    pub fn apply_interface_palette(&mut self, cx: &mut Context<Self>) {
        let mut effective = self.preferences.interface.clone();
        effective.theme = effective.effective_theme(self.discord_entitled());
        if self.preferences.reduce_motion {
            effective.windows = 100;
        }
        let mut colors = Palette::from_preferences(&effective, self.interface_runtime.color);
        colors.text_scale = self.preferences.scale;
        colors.performance = self.preferences.reduce_motion;
        if self.preferences.reduce_motion {
            colors.panel_blur = 0.;
        }
        let previous = palette(cx);
        cx.set_global(Theme(colors));
        if previous.accent != colors.accent
            || previous.light != colors.light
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
    pub(super) fn choose_appearance(&mut self, appearance: Appearance, cx: &mut Context<Self>) {
        self.update_interface(|p| p.appearance = appearance, cx);
    }
    pub(super) fn choose_accent(&mut self, accent: Accent, cx: &mut Context<Self>) {
        self.update_interface(|p| p.accent = accent, cx);
    }
    pub(super) fn choose_theme(&mut self, theme: InterfaceTheme, cx: &mut Context<Self>) {
        if theme != InterfaceTheme::Standard && !self.discord_entitled() {
            return;
        }
        self.update_interface(|p| p.theme = theme, cx);
    }
    pub(super) fn choose_launch_effect(&mut self, effect: LaunchEffect, cx: &mut Context<Self>) {
        if !effect.free() && !self.discord_entitled() {
            return;
        }
        self.update_interface(|p| p.launch_effect = effect, cx);
    }
    pub fn preview_glass(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let bounds = self.interface_runtime.glass_bounds.get();
        let width = f32::from(bounds.size.width);
        if width > 0. {
            self.preferences.interface.windows =
                ((f32::from(position.x - bounds.origin.x) / width).clamp(0., 1.) * 100.).round()
                    as u8;
            self.apply_interface_palette(cx);
        }
    }
    pub fn finish_glass(&mut self, cx: &mut Context<Self>) {
        if self.interface_runtime.glass_dragging {
            self.interface_runtime.glass_dragging = false;
            let value = self.preferences.interface.windows;
            self.choose_glass(value, cx);
        }
    }
    pub(super) fn choose_glass(&mut self, value: u8, cx: &mut Context<Self>) {
        self.update_interface(|p| p.windows = value.min(100), cx);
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
