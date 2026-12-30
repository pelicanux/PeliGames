use super::backend::RGBMenu;
use super::*;
use peligames_desktop::interface::{InterfaceTheme, display_rgb};
impl Shell {
    fn rgb_text(&self, key: &str) -> String {
        self.i18n.section("ui-openrgb-preferences", key)
    }
    pub(super) fn openrgb_preferences(&self, scale: f32, cx: &mut Context<Self>) -> Div {
        let config = &self.preferences.interface.openrgb;
        let runtime = &self.interface_runtime;
        let device = runtime.devices.iter().find(|d| d.key == config.device);
        let heading = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                self.section_heading(
                    cx,
                    "interface-chainLinked",
                    "OpenRGB".into(),
                    self.rgb_text("your_pc_lighting_color_in_the_launcher"),
                    scale,
                )
                .flex_1(),
            )
            .child(badge(cx, self.rgb_text(runtime.status)));
        let enabled = config.enabled;
        let toggle=div().id("interface-openrgb").debug_selector(||"interface-openrgb".into()).focusable().flex().items_center().gap(px(12.)).cursor_pointer()
   .child(div().w(px(40.)).h(px(23.)).rounded_full().border_1().border_color(palette(cx).line)
    .bg(if enabled{rgb(palette(cx).accent)}else{rgba(0xffffff1f)})
    .child(div().size(px(17.)).m(px(2.)).ml(px(if enabled{19.}else{2.})).rounded_full().bg(rgb(0xffffff))))
   .child(div().flex_1().child(copy(cx,self.rgb_text("sync_color_with_openrgb"),14.*scale)).child(copy(cx,self.rgb_text("reconnects_automatically_your_previous_color_returns_when_disabled_or_disconnected"),12.*scale)))
   .on_click(cx.listener(move|s,_,_,cx|s.update_interface(|p|p.openrgb.enabled=!enabled,cx)))
   .on_key_down(cx.listener(move|s,e:&KeyDownEvent,_,cx|{if matches!(e.keystroke.key.as_str(),"enter"|"space"){s.update_interface(|p|p.openrgb.enabled=!enabled,cx);cx.stop_propagation();}}));
        let mut content = card(cx).mt(px(16.)).child(heading).child(toggle);
        if enabled {
            content = content.child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(12.))
                    .my(px(18.))
                    .child(
                        div()
                            .w(px(110.))
                            .child(copy(cx, self.rgb_text("local_sdk_port"), 13. * scale))
                            .child(
                                div()
                                    .mt(px(7.))
                                    .p(px(8.))
                                    .rounded(px(8.))
                                    .border_1()
                                    .border_color(palette(cx).line)
                                    .bg(palette(cx).card)
                                    .child(runtime.port.clone())
                                    .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                                        if e.keystroke.key == "enter" {
                                            s.save_rgb_port(cx);
                                            cx.stop_propagation();
                                        }
                                    })),
                            ),
                    )
                    .child(
                        button(cx, "openrgb-reconnect", self.rgb_text("reconnect")).on_click(
                            cx.listener(|s, _, _, cx| {
                                s.save_rgb_port(cx);
                                if !s.interface_runtime.busy {
                                    s.start_openrgb(cx);
                                }
                            }),
                        ),
                    ),
            );
            let device_options = runtime
                .devices
                .iter()
                .map(|d| (d.key.clone(), d.name.clone()))
                .collect();
            let mut zone_options = vec![("-1".into(), self.rgb_text("device_average"))];
            if let Some(device) = device {
                zone_options.extend(
                    device
                        .zones
                        .iter()
                        .enumerate()
                        .map(|(i, z)| (i.to_string(), z.name.clone())),
                );
            }
            content = content.child(
                div()
                    .my(px(16.))
                    .flex()
                    .flex_wrap()
                    .gap(px(14.))
                    .child(
                        self.rgb_selection(
                            RGBMenu::Device,
                            self.rgb_text("device"),
                            device
                                .map(|d| d.name.clone())
                                .unwrap_or(self.rgb_text("waiting_for_device")),
                            device_options,
                            cx,
                        ),
                    )
                    .child(self.rgb_selection(
                        RGBMenu::Zone,
                        self.rgb_text("zone"),
                        if config.zone >= 0 {
                            device
                                .and_then(|d| d.zones.get(config.zone as usize))
                                .map(|z| z.name.clone())
                                .unwrap_or(self.rgb_text("waiting_for_device"))
                        } else {
                            self.rgb_text("device_average")
                        },
                        zone_options,
                        cx,
                    )),
            );
            if let Some(color) = runtime.color {
                let hex = |[red, green, blue]: [u8; 3]| u32::from_be_bytes([0, red, green, blue]);
                let shown = display_rgb(color);
                content = content.child(self.rgb_color(hex(color), "received_color", scale, cx));
                if shown != color {
                    content = content.child(self.rgb_color(
                        hex(shown),
                        "interface_color_brightness_adjusted_for_readability",
                        scale,
                        cx,
                    ));
                }
            }
            let fixed = match self.active_theme() {
                InterfaceTheme::Hackerman => {
                    Some("hackerman_keeps_its_green_palette_sync_applies_to_standard_and_neon_wave")
                }
                InterfaceTheme::PixelValley => {
                    Some("pixel_valley_keeps_its_wood_colors_sync_applies_to_standard_and_neon_wave")
                }
                InterfaceTheme::Cartridge => {
                    Some("cartridge_keeps_its_colored_bands_sync_applies_to_standard_and_neon_wave")
                }
                InterfaceTheme::SixteenBits => Some(
                    "sixteen_bits_keeps_its_gray_and_purple_sync_applies_to_standard_and_neon_wave",
                ),
                InterfaceTheme::Standard | InterfaceTheme::NeonWave => None,
            };
            if let Some(note) = fixed {
                content = content.child(div().mt(px(12.)).child(copy(
                    cx,
                    self.rgb_text(note),
                    13. * scale,
                )));
            }
            if let Some(error) = &runtime.error {
                content = content.child(div().mt(px(12.)).child(copy(
                    cx,
                    error.clone(),
                    13. * scale,
                )));
            }
        }
        content.child(div().mt(px(16.)).child(copy(cx,self.rgb_text("in_openrgb_enable_sdk_server_start_server_default_port_6742_works_with_rpm_deb_appimage_"),12.*scale)))
    }
    fn rgb_color(&self, color: u32, key: &str, scale: f32, cx: &App) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .mt(px(8.))
            .text_size(px(13. * scale))
            .child(
                div()
                    .size(px(22.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(palette(cx).line)
                    .bg(rgb(color)),
            )
            .child(format!("#{color:06X}"))
            .child(copy(cx, self.rgb_text(key), 12. * scale))
    }
    fn rgb_selection(
        &self,
        menu: RGBMenu,
        label: String,
        current: String,
        options: Vec<(String, String)>,
        cx: &mut Context<Self>,
    ) -> Div {
        let enabled = !options.is_empty();
        let open = self.interface_runtime.menu == Some(menu);
        div()
            .relative()
            .min_w(px(180.))
            .flex_1()
            .child(copy(cx, label, 13. * self.preferences.scale))
            .child(
                button(
                    cx,
                    if menu == RGBMenu::Device {
                        "openrgb-device"
                    } else {
                        "openrgb-zone"
                    },
                    current,
                )
                .mt(px(7.))
                .w_full()
                .justify_between()
                .child(icon(cx, "chevronDown").size(px(14.)))
                .when(!enabled, |s| s.opacity(0.5))
                .on_click(cx.listener(move |s, _, _, cx| {
                    if enabled {
                        s.interface_runtime.menu = if open { None } else { Some(menu) };
                        cx.notify();
                    }
                })),
            )
            .when(open, |s| {
                s.child(
                    div()
                        .id(if menu == RGBMenu::Device {
                            "openrgb-device-options"
                        } else {
                            "openrgb-zone-options"
                        })
                        .absolute()
                        .top(px(62.))
                        .left_0()
                        .w_full()
                        .max_h(px(190.))
                        .overflow_y_scroll()
                        .p(px(5.))
                        .bg(rgb(palette(cx).surface))
                        .rounded(px(12.))
                        .border_1()
                        .border_color(palette(cx).line)
                        .children(options.into_iter().map(|(value, label)| {
                            div()
                                .id(SharedString::from(format!(
                                    "rgb-option-{}-{value}",
                                    if menu == RGBMenu::Device {
                                        "device"
                                    } else {
                                        "zone"
                                    }
                                )))
                                .p(px(8.))
                                .text_size(px(13.))
                                .cursor_pointer()
                                .hover(|s| s.bg(palette(cx).card2))
                                .child(label)
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.interface_runtime.menu = None;
                                    s.update_interface(
                                        |p| match menu {
                                            RGBMenu::Device => {
                                                p.openrgb.device = value.clone();
                                                p.openrgb.zone = -1;
                                            }
                                            RGBMenu::Zone => {
                                                p.openrgb.zone = value.parse().unwrap_or(-1)
                                            }
                                        },
                                        cx,
                                    );
                                }))
                        })),
                )
            })
    }
}
