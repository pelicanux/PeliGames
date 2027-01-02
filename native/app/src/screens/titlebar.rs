//! Structure and measurements from TitleBar.tsx, titlebarControls.css and modern.css.
use crate::{
    navigation::{Route, SettingsPage},
    state::Shell,
    widgets::*,
};
use gpui::{prelude::*, *};
use peligames_desktop::interface::InterfaceTheme;
pub(crate) const HEIGHT: f32 = 44.;

/// Of the bar drawn now: the full screen has a bigger one over the screens of the window.
struct Height(f32);
impl Global for Height {}

/// Where the dialogs and the pages start.
pub(crate) fn height(cx: &App) -> f32 {
    cx.try_global::<Height>().map_or(HEIGHT, |height| height.0)
}

pub(super) fn set_height(now: f32, cx: &mut App) {
    if height(cx) != now {
        cx.set_global(Height(now));
    }
}

/// The tag of the general actions, which hangs from the top of the window.
const TAG_HEIGHT: f32 = 38.;
const FULL_SCREEN: &str = "enter-full-screen";
// Modern theme: modern.css 32–35, 235–239; dimensions from titlebarControls.css.
fn chrome(
    shell: &Shell,
    id: &'static str,
    drawing: &str,
    control: bool,
    hovered: bool,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let close = id == "close";
    let updater = shell.launcher_updates.read(cx);
    let checking = id == "update" && updater.checking();
    let download = updater.downloading().filter(|_| id == "update");
    let update_available = updater.available();
    let disabled =
        id != "notifications" && shell.chrome_blocked(cx) || id == "update" && updater.busy();
    let update_tip = updater.tip(&shell.i18n, &shell.preferences.language);
    let labels = |s: &Shell| match id {
        "update" => update_tip.clone(),
        "credits" => s.i18n.section("credits", "button"),
        "quick-settings" => s.i18n.section("settings", "title"),
        "notifications" => s.i18n.section("ui-notification-center", "notifications"),
        SOCIAL => "PeliSocial".into(),
        FULL_SCREEN => format!("{} (F11)", s.i18n.section("full-screen", "title")),
        _ => id.into(),
    };
    let handle = shell.chrome_focus(id, cx);
    let anchor = shell.hints.register(id.into(), labels(shell));
    let indicator = if id == "notifications" {
        shell.chrome_ui.store.items.iter().any(|n| n.unread)
    } else {
        id == "update" && update_available && download.is_none()
    };
    let selected = match id {
        "quick-settings" => shell.titlebar_settings_selected(),
        SOCIAL => shell.social.read(cx).is_open(),
        "notifications" => shell.chrome_ui.popup == Some(crate::screens::chrome::Popup::Bell),
        _ => false,
    };
    let colors = palette(cx);
    let amount = shell.nav_motion.borrow_mut().sample_color(
        &format!("titlebar-{id}"),
        hovered && !disabled,
        shell.animation_epoch.elapsed().as_secs_f64(),
        shell.preferences.reduce_motion,
        0.15,
    );
    let normal = if control { 0.045 } else { 0. };
    let background = if selected {
        Hsla::from(rgb(colors.accent)).opacity(0.18)
    } else if close {
        let rest = Rgba::from(gpui::white().opacity(normal));
        let hot = Rgba::from(rgb(0xef4444));
        Hsla::from(Rgba {
            r: rest.r * (1. - amount) + hot.r * amount,
            g: rest.g * (1. - amount) + hot.g * amount,
            b: rest.b * (1. - amount) + hot.b * amount,
            a: rest.a * (1. - amount) + hot.a * amount,
        })
    } else {
        gpui::white().opacity(normal + (0.08 - normal) * amount)
    };
    let border_color = if close && amount > 0.01 {
        let base = Rgba::from(colors.line);
        let hot = Rgba::from(rgb(0xff6b6b));
        Hsla::from(Rgba {
            r: base.r * (1. - amount) + hot.r * amount,
            g: base.g * (1. - amount) + hot.g * amount,
            b: base.b * (1. - amount) + hot.b * amount,
            a: base.a * (1. - amount) + hot.a * amount,
        })
    } else {
        Hsla::from(colors.line)
    };
    let ink = if selected {
        rgb(colors.accent)
    } else if close && hovered && !disabled {
        rgb(0xffffff)
    } else if hovered && !disabled {
        rgb(colors.text)
    } else {
        rgb(colors.muted)
    };
    let finish = control
        .then(|| {
            let hover = if disabled { 0. } else { amount };
            window_control::Finish::new(colors.theme, id, hover, colors.performance)
        })
        .flatten();
    let ink = finish.as_ref().map_or(ink.into(), |finish| finish.ink);
    div()
        .id(id)
        .debug_selector(move || id.into())
        .when(!disabled, |d| d.track_focus(&handle).tab_index(0))
        .relative()
        .when(disabled && !checking && download.is_none(), |d| {
            d.opacity(0.3)
        })
        .child(crate::widgets::hint::anchor(anchor))
        .when(indicator, |d| {
            d.child(
                div()
                    .absolute()
                    .top(px(2.))
                    .right(px(3.))
                    .size(px(6.))
                    .rounded_full()
                    .bg(rgb(palette(cx).accent)),
            )
        })
        .when(checking, |d| {
            // .launcher-update-ring: centered on the button, which is wider than the ring.
            d.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .debug_selector(|| "launcher-update-ring".into())
                            .size(px(28.))
                            .flex_shrink_0()
                            .child(ring(shell.preferences.reduce_motion, cx)),
                    ),
            )
        })
        .map(|d| match download {
            // The speed is beside the ring, so the tag gets wider for it.
            Some(_) => d.px(px(5.)).gap(px(5.)),
            None => d.w(px(if control { 28. } else { 34. })),
        })
        .h(px(if control { 26. } else { 30. }))
        .rounded(px(if control { 8. } else { 10. }))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .when(control, |b| b.border_1().border_color(border_color))
        .when(close && amount > 0.01, |b| {
            b.shadow(vec![BoxShadow {
                color: Hsla::from(rgb(0xef4444)).opacity(0.55 * amount),
                offset: point(px(0.), px(0.)),
                blur_radius: px(8.),
                spread_radius: px(1.),
            }])
        })
        .on_hover(cx.listener(move |s, over, _, cx| {
            if *over {
                s.begin_hint(id, false, cx);
            } else {
                s.hints.leave(id);
            }
            if *over {
                s.chrome_hover = Some(id);
            } else if s.chrome_hover == Some(id) {
                s.chrome_hover = None;
            }
            cx.notify();
        }))
        .on_key_down(cx.listener(move |s, e: &KeyDownEvent, w, cx| {
            if ["enter", "space"].contains(&e.keystroke.key.as_str()) && !disabled {
                match id {
                    "minimize" => w.minimize_window(),
                    "maximize" => w.zoom_window(),
                    "close" if s.may_close(cx) => w.remove_window(),
                    "close" => {}
                    FULL_SCREEN => s.toggle_full_screen(w, cx),
                    SOCIAL => s.toggle_social(cx),
                    _ => s.activate_chrome(id, w, cx),
                }
                cx.stop_propagation();
            }
        }))
        .on_click(cx.listener(move |s, _, window, cx| {
            if disabled {
                return;
            }
            cx.stop_propagation();
            match id {
                "minimize" => window.minimize_window(),
                "maximize" => window.zoom_window(),
                "close" if s.may_close(cx) => window.remove_window(),
                FULL_SCREEN => s.toggle_full_screen(window, cx),
                SOCIAL => s.toggle_social(cx),
                "update" | "credits" | "quick-settings" | "notifications" => {
                    s.activate_chrome(id, window, cx)
                }
                _ => {}
            }
        }))
        .bg(background)
        .map(|button| match finish {
            Some(finish) => finish.apply(button),
            None => button,
        })
        .text_color(ink)
        .map(|d| match download {
            Some(progress) => {
                let speed = crate::screens::chrome::updates::speed(
                    progress.bytes_per_second,
                    &shell.preferences.language,
                );
                d.children(download_progress(drawing, progress.percent, speed, cx))
            }
            None => {
                let size = px(if control { 14. } else { 16. });
                d.child(icons::icon_colored(drawing, ink).size(size))
            }
        })
        .into_any_element()
}

/// The ring that fills around the icon, and the speed.
fn download_progress(drawing: &str, percent: u64, speed: String, cx: &App) -> [Div; 2] {
    let ink = rgb(palette(cx).text);
    let ring = div()
        .debug_selector(|| "launcher-download-ring".into())
        .relative()
        .flex_shrink_0()
        .size(px(26.))
        .flex()
        .items_center()
        .justify_center()
        .child(div().absolute().inset_0().child(progress_ring::progress_ring(percent, 26., ink)))
        .child(icons::icon_colored(drawing, ink).size(px(12.)));
    let speed = div()
        .debug_selector(|| "launcher-download-speed".into())
        // Room for the longest one, so that the tag does not move with each number.
        .min_w(px(60.))
        .text_size(px(11.))
        .text_color(ink)
        .whitespace_nowrap()
        .child(speed);
    [ring, speed]
}

const BRAND: &str = "titlebar-brand";
/// What opens the community from the other pages.
const SOCIAL: &str = "titlebar-social";

fn brand_glow(colors: theme::Palette, text_size: f32, amount: f32) -> impl IntoElement {
    canvas(
        move |_, window, _| {
            let accent = Hsla::from(rgb(colors.accent));
            let neutral = if colors.light {
                rgb(0x7482a0).into()
            } else {
                white()
            };
            [((0.18, 0.33), 1.5), ((0.07, 0.15), 3.5)].map(|((peli, games), radius)| {
                let run = |len, color: Hsla| {
                    // The shadow needs its own alpha instead of blending with opaque text.
                    let mut style = window.text_style();
                    style.color = color;
                    style.to_run(len)
                };
                let line = window.text_system().shape_line(
                    "PeliGames".into(),
                    px(text_size),
                    &[
                        run(4, neutral.opacity(peli * amount / 8.)),
                        run(5, accent.opacity(games * amount / 8.)),
                    ],
                    None,
                );
                (line, radius)
            })
        },
        |bounds, rings, window, cx| {
            for (line, radius) in rings {
                for index in 0..8 {
                    let angle = index as f32 * std::f32::consts::TAU / 8.;
                    let offset = point(px(angle.cos() * radius), px(angle.sin() * radius));
                    let _ = line.paint(bounds.origin + offset, px(32.), window, cx);
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

/// What turns around the button while there is an answer to come.
fn ring(still: bool, cx: &App) -> AnyElement {
    let ring = crate::widgets::icons::icon(cx, "launcher-check-ring").size(px(28.));
    if still {
        return ring.into_any_element();
    }
    let turn = Animation::new(std::time::Duration::from_secs(1)).repeat();
    ring.with_animation("launcher-ring", turn, |ring, t| {
        ring.with_transformation(Transformation::rotate(percentage(t)))
    })
    .into_any_element()
}

impl Shell {
    pub(crate) fn titlebar_settings_selected(&self) -> bool {
        self.chrome_ui.popup == Some(crate::screens::chrome::Popup::Settings)
            || (self.route == Route::Settings && self.settings_page == SettingsPage::Tools)
    }
    fn titlebar_tag(&self, cx: &mut Context<Self>) -> Div {
        // The library and the members have the button of the community.
        let away = self.route != Route::Library && self.members_slot == 0. && !self.visiting(cx);
        let social = away.then_some((SOCIAL, crate::screens::social::ICON));
        let actions = [
            ("update", "update"),
            ("credits", "info-title"),
            ("quick-settings", "settings-title"),
            ("notifications", "bell"),
        ];
        div()
            .debug_selector(|| "titlebar-tag".into())
            .relative()
            .h(px(TAG_HEIGHT))
            .px(px(hanging_tag::SLOPE + 5.))
            .flex()
            .items_center()
            .gap(px(2.))
            .child(hanging_tag::hanging_tag(cx))
            .children(social.into_iter().chain(actions).map(|(id, drawing)| {
                chrome(self, id, drawing, false, self.chrome_hover == Some(id), cx)
            }))
    }
    pub fn titlebar(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let colors = palette(cx);
        let brightness = self.nav_motion.borrow_mut().sample_color(
            BRAND,
            self.chrome_hover == Some(BRAND),
            self.animation_epoch.elapsed().as_secs_f64(),
            self.preferences.reduce_motion,
            0.22,
        );
        let brand_size = if colors.theme == InterfaceTheme::Hackerman { 26. } else { 30. };
        let bar = div()
            .debug_selector(|| "window-titlebar".into())
            .h(px(HEIGHT))
            .flex_shrink_0()
            .pl(px(11.))
            .pr(px(16.))
            .flex()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(if colors.theme == InterfaceTheme::NeonWave {
                rgba(0xa96eff2e)
            } else {
                rgba(0xffffff0d)
            })
            .bg(if colors.light {
                rgba(0xfafaff99)
            } else {
                rgba(0x0e0f188c)
            })
            .rounded_t(px(16.))
            .when_some(cover_frame::CoverFrame::of(cx).and_then(|it| it.bands()), |d, b| d.child(b))
            .child(
                div()
                    .id(BRAND)
                    .debug_selector(|| BRAND.into())
                    .relative()
                    .flex()
                    .font_family(typography::RETRO)
                    .text_size(px(brand_size))
                    .line_height(px(32.))
                    .when(brightness > 0.001, |d| {
                        d.child(brand_glow(colors, brand_size, brightness))
                    })
                    .child("Peli")
                    .child(div().text_color(rgb(colors.accent)).child("Games"))
                    .on_hover(cx.listener(|s, over, _, cx| {
                        if *over {
                            s.chrome_hover = Some(BRAND);
                        } else if s.chrome_hover == Some(BRAND) {
                            s.chrome_hover = None;
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("titlebar-drag")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .children(self.running_indicator(window, cx))
                    .children(self.matrix_call_indicator(cx))
                    // As high as the bar, for the tag to begin at the top of the window.
                    .child(div().h(px(HEIGHT - 1.)).mr(px(6.)).child(self.titlebar_tag(cx)))
                    .child(chrome(
                        self,
                        FULL_SCREEN,
                        "fullscreen",
                        true,
                        self.chrome_hover == Some(FULL_SCREEN),
                        cx,
                    ))
                    .child(chrome(
                        self,
                        "minimize",
                        "minimize",
                        true,
                        self.chrome_hover == Some("minimize"),
                        cx,
                    ))
                    .child(chrome(
                        self,
                        "maximize",
                        "maximize",
                        true,
                        self.chrome_hover == Some("maximize"),
                        cx,
                    ))
                    .child(chrome(
                        self,
                        "close",
                        "close",
                        true,
                        self.chrome_hover == Some("close"),
                        cx,
                    )),
            );
        if self
            .nav_motion
            .borrow()
            .moving(self.animation_epoch.elapsed().as_secs_f64())
        {
            window.request_animation_frame();
        }
        bar
    }
}
