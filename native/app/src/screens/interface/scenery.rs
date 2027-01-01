//! What is behind the launcher in the standard theme: its own background, a color or a picture.
use super::{picker::Target, slider::Slider, *};
use crate::widgets::progress_outline::{Progress, progress_outline};
use peligames_desktop::{
    interface::{InterfaceTheme, Preferences, Scenery},
    kept_picture::Place,
};
use std::time::Instant;

const PICK: &str = "interface-background-pick";

/// The picture behind the window, and the one that is being read.
#[derive(Default)]
pub struct Picture {
    pub path: Option<std::path::PathBuf>,
    reading: Option<Instant>,
    /// Since when its colors are being looked for.
    searching: Option<Instant>,
    /// It was seen that it has no color to follow.
    gray: bool,
}

impl Shell {
    /// The picture of the person, when it is what is behind the window.
    pub(crate) fn window_picture(&self, radius: f32, cx: &App) -> Option<AnyElement> {
        let chosen = &self.preferences.interface.background;
        let standard = self.active_theme() == InterfaceTheme::Standard;
        let path = self.interface_runtime.picture.path.clone();
        let path = path.filter(|_| standard && chosen.kind == Scenery::Picture)?;
        let veil = Hsla::from(rgb(palette(cx).background)).opacity(chosen.veil as f32 / 100.);
        let layer = || div().absolute().inset_0().rounded(px(radius));
        Some(
            layer()
                .debug_selector(|| "window-picture".into())
                .child(
                    img(path)
                        .absolute()
                        .inset_0()
                        .size_full()
                        .rounded(px(radius))
                        .object_fit(ObjectFit::Cover),
                )
                .child(layer().bg(veil))
                .into_any_element(),
        )
    }

    fn choose_scenery(&mut self, kind: Scenery, cx: &mut Context<Self>) {
        if self.palette_locked(cx) {
            return;
        }
        if kind == Scenery::Picture && self.interface_runtime.picture.path.is_none() {
            self.pick_window_picture(cx);
        } else {
            self.update_interface(|p| p.background.kind = kind, cx);
        }
    }

    fn pick_window_picture(&mut self, cx: &mut Context<Self>) {
        if self.interface_runtime.picture.reading.is_some() {
            return;
        }
        self.pick_background(
            Place::Window,
            |shell, _| shell.interface_runtime.picture.reading = Some(Instant::now()),
            |shell, kept, cx| {
                shell.interface_runtime.picture.reading = None;
                if let Some(path) = kept {
                    shell.interface_runtime.picture.path = Some(path);
                    shell.interface_runtime.picture.gray = false;
                    let followed = shell.preferences.interface.background.accent.is_some();
                    let change = |p: &mut Preferences| {
                        p.background.kind = Scenery::Picture;
                        // They were of the picture before.
                        p.background.accents.clear();
                        p.background.accent = None;
                    };
                    shell.update_interface(change, cx);
                    if followed {
                        shell.find_picture_colors(cx);
                    }
                }
            },
            cx,
        );
    }

    /// The color of the picture that the launcher follows, if it does.
    pub(super) fn picture_accent(&self) -> Option<u32> {
        let background = &self.preferences.interface.background;
        background.accent.filter(|_| background.kind == Scenery::Picture)
    }

    fn follow_picture_color(&mut self, color: Option<u32>, cx: &mut Context<Self>) {
        self.update_interface(|p| p.background.accent = color, cx);
    }

    fn toggle_picture_colors(&mut self, cx: &mut Context<Self>) {
        let background = &self.preferences.interface.background;
        if background.accent.is_some() {
            self.follow_picture_color(None, cx);
        } else if let Some(&first) = background.accents.first() {
            self.follow_picture_color(Some(first), cx);
        } else {
            self.find_picture_colors(cx);
        }
    }

    /// Looks for the colors of the picture and follows the strongest one.
    fn find_picture_colors(&mut self, cx: &mut Context<Self>) {
        let picture = &mut self.interface_runtime.picture;
        if picture.searching.is_some() {
            return;
        }
        picture.searching = Some(Instant::now());
        let path = picture.path.clone();
        let services = self.services.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { services.picture_colors(Place::Window) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                let picture = &mut shell.interface_runtime.picture;
                picture.searching = None;
                if picture.path != path {
                    return;
                }
                match found {
                    Ok(colors) => {
                        picture.gray = colors.is_empty();
                        let change = |p: &mut Preferences| {
                            p.background.accent = colors.first().copied();
                            p.background.accents = colors;
                        };
                        shell.update_interface(change, cx);
                    }
                    Err(error) => {
                        let source = shell.interface_text("background");
                        shell.push_notice("error", Some(&source), error, None, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The switch to follow the colors of the picture and, when it is on, which one.
    fn picture_colors(&self, cx: &mut Context<Self>) -> Div {
        const SWITCH: &str = "interface-picture-colors";
        let background = &self.preferences.interface.background;
        let picture = &self.interface_runtime.picture;
        let on = background.accent.is_some() || picture.searching.is_some();
        let hint = match picture.gray {
            true => "picture_without_colors",
            false => "picture_colors_hint",
        };
        let texts = [self.interface_text("picture_colors"), self.interface_text(hint)];
        let [title, hint] = texts;
        let dots = background.accents.iter().enumerate().map(|(index, &color)| {
            let chosen = background.accent == Some(color);
            div()
                .id(("interface-picture-color", index))
                .debug_selector(move || format!("interface-picture-color-{index}"))
                .size(px(28.))
                .rounded(px(if chosen { 7. } else { 14. }))
                .border_1()
                .border_color(rgba(0xffffff22))
                .bg(rgb(color))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .when(chosen, |d| d.child(icon(cx, "interface-check").size(px(19.))))
                .on_click(cx.listener(move |s, _, _, cx| s.follow_picture_color(Some(color), cx)))
        });
        let dots = background
            .accent
            .is_some()
            .then(|| div().flex().flex_wrap().gap(px(10.)).children(dots.collect::<Vec<_>>()));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(20.))
            .child(
                toggle::row(cx, SWITCH, title, hint, on)
                    .on_click(cx.listener(|s, _, _, cx| s.toggle_picture_colors(cx))),
            )
            .children(dots)
    }

    /// A choice, with a sample of it over its name.
    fn scenery_option(&self, kind: Scenery, scale: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let colors = palette(cx);
        let chosen = self.preferences.interface.background.kind == kind;
        let (id, name) = match kind {
            Scenery::Theme => ("interface-background-theme", "background_standard"),
            Scenery::Color => ("interface-background-color", "background_color"),
            Scenery::Picture => ("interface-background-picture", "background_picture"),
        };
        let accent = Hsla::from(rgb(colors.accent));
        let busy = self.interface_runtime.picture.reading.filter(|_| kind == Scenery::Picture);
        let has_picture = self.interface_runtime.picture.path.is_some();
        let change = (kind == Scenery::Picture && has_picture && !self.palette_locked(cx))
            .then(|| self.change_picture(scale, cx));
        let sample = div().absolute().inset_0().rounded_t(px(11.)).clip_corners();
        let sample = match (kind, &self.interface_runtime.picture.path) {
            (Scenery::Picture, Some(path)) => {
                sample.child(img(path.clone()).size_full().object_fit(ObjectFit::Cover))
            }
            (Scenery::Picture, None) => sample
                .flex()
                .items_center()
                .justify_center()
                .bg(colors.card2)
                .child(icon_colored("interface-image", rgb(colors.muted)).size(px(24.))),
            (Scenery::Color, _) => sample.bg(rgb(self.background_color())),
            (Scenery::Theme, _) => {
                let base = rgb(if colors.light { 0xf4f5f9 } else { 0x101119 });
                let glow = Hsla::from(base).blend(accent.opacity(0.3));
                let from = linear_color_stop(glow, 0.);
                sample.bg(linear_gradient(135., from, linear_color_stop(base, 0.8)))
            }
        };
        div()
            .id(id)
            .debug_selector(move || id.into())
            .relative()
            .flex_1()
            .min_w(px(180.))
            .rounded(px(12.))
            .border_1()
            .border_color(if chosen { accent.opacity(0.7) } else { colors.line.into() })
            .bg(if chosen { accent.opacity(0.12) } else { colors.card.into() })
            .cursor_pointer()
            .tab_index(0)
            .hover(move |d| d.border_color(accent.opacity(0.7)))
            .child(div().relative().w_full().h(px(116.)).child(sample).children(change))
            .child(
                div()
                    .px(px(11.))
                    .py(px(9.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .text_size(px(13. * scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(div().min_w_0().truncate().child(self.interface_text(name)))
                    .child(radio(cx, chosen)),
            )
            .children(busy.map(|since| {
                let still = self.preferences.reduce_motion;
                progress_outline(Progress::Unknown { since }, px(12.), accent, still)
            }))
            .on_click(cx.listener(move |s, _, _, cx| s.choose_scenery(kind, cx)))
    }

    /// How the chosen picture is seen and the colors that it gives, side by side.
    fn picture_details(&self, scale: f32, cx: &mut Context<Self>) -> Div {
        let interface = &self.preferences.interface;
        let veil = interface.background.veil;
        let half = || div().flex_1().min_w(px(280.));
        let softness = half()
            .child(
                div()
                    .mb(px(8.))
                    .flex()
                    .justify_between()
                    .text_size(px(14.))
                    .child(self.interface_text("picture_veil"))
                    .child(format!("{veil}%")),
            )
            .child(self.slider(Slider::Veil, veil, cx));
        div()
            .mt(px(18.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(36.))
            .gap_y(px(12.))
            .child(softness)
            .when(!interface.openrgb.enabled, |d| d.child(half().child(self.picture_colors(cx))))
            .text_size(px(13. * scale))
    }

    /// Over the picture itself, to put another one in its place.
    fn change_picture(&self, scale: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let accent = Hsla::from(rgb(palette(cx).accent));
        div()
            .id(PICK)
            .debug_selector(|| PICK.into())
            .absolute()
            .right(px(8.))
            .bottom(px(8.))
            .px(px(11.))
            .py(px(5.))
            .rounded_full()
            .border_1()
            .border_color(white().opacity(0.25))
            .bg(black().opacity(0.62))
            .text_size(px(12. * scale))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(white())
            .tab_index(0)
            .hover(move |d| d.border_color(accent).bg(black().opacity(0.82)))
            .child(self.interface_text("another_picture"))
            .on_click(cx.listener(|s, _, _, cx| {
                cx.stop_propagation();
                s.pick_window_picture(cx);
            }))
    }

    pub(super) fn interface_scenery(&self, scale: f32, cx: &mut Context<Self>) -> Div {
        let background = &self.preferences.interface.background;
        let locked = self.palette_locked(cx);
        let details = match background.kind {
            _ if locked => None,
            Scenery::Theme => None,
            Scenery::Color => Some(self.color_picker(Target::Background, scale, cx)),
            Scenery::Picture => Some(self.picture_details(scale, cx)),
        };
        card(cx)
            .debug_selector(|| "interface-scenery".into())
            .mt(px(16.))
            .child(self.section_heading(
                cx,
                "interface-image",
                self.interface_text("background"),
                self.interface_text("background_hint"),
                scale,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(12.))
                    .when(locked, |d| d.opacity(0.5))
                    .children(Scenery::ALL.map(|kind| self.scenery_option(kind, scale, cx))),
            )
            .children(details)
    }
}
