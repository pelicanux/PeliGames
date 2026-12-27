//! Drawing of the tour, from WelcomeModal.tsx and the final rules of WelcomeModal.css.
use super::{Event, Slide, Tour, art, slides::Content};
use crate::{
    i18n::Translations,
    widgets::{
        brand,
        dialog::modern::Look,
        icons::icon,
        palette, selection,
        typography::{self, spaced},
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::interface::InterfaceTheme;
use std::time::Duration;

const PADDING: f32 = 32.;
const GAP: f32 = 20.;
const REVEAL: Duration = Duration::from_millis(300);
const FLOAT: Duration = Duration::from_secs(6);

/// Width of the text and of the picture: `.9fr` and `1.15fr`.
fn columns(dialog: f32) -> (f32, f32) {
    let content = dialog - 2. - PADDING * 2. - GAP;
    (content * 0.9 / 2.05, content * 1.15 / 2.05)
}

fn languages(i18n: &Translations) -> [(&'static str, String); 3] {
    [
        ("auto", i18n.section("localization", "automatic")),
        ("pt-BR", "Português (Brasil)".into()),
        ("en", "English".into()),
    ]
}

impl Tour {
    pub(super) fn layer(
        &mut self,
        i18n: &Translations,
        language: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let look = Look::of(cx);
        let slide = self.slide(cx);
        let width = (f32::from(window.viewport_size().width) - 40.).min(1180.);
        let picture = self.picture(slide, columns(width).1, look.line, window, cx);
        if !self.focus.contains_focused(window, cx) {
            self.focus.focus(window);
        }
        self.controls.begin();
        let header = self.header(i18n, language, look, window, cx);
        let menu = self
            .languages
            .then(|| self.language_menu(i18n, language, look, window, cx));
        let body = self.slide_view(slide, i18n, picture, width, look, window, cx);
        let footer = self.footer(i18n, look, window, cx);
        let dialog = look
            .dialog("welcome-tour", px(width), window)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|tour, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" if tour.languages => tour.languages = false,
                    "escape" => tour.close(Event::Started, cx),
                    "tab" => tour.controls.cycle(event.keystroke.modifiers.shift, window, cx),
                    _ => return,
                }
                cx.notify();
                cx.stop_propagation();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|tour, _, _, cx| {
                    tour.controls.hide_focus();
                    tour.languages = false;
                    cx.notify();
                }),
            )
            .child(header)
            .child(body)
            .child(footer)
            .children(menu);
        look.overlay("welcome-overlay", dialog, cx).into_any_element()
    }

    fn header(
        &self,
        i18n: &Translations,
        language: &str,
        look: Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let colors = palette(cx);
        let name = if colors.theme == InterfaceTheme::Hackerman { 26. } else { 30. };
        let selected = languages(i18n)
            .into_iter()
            .find_map(|(id, label)| (id == language).then_some(label))
            .unwrap_or_default();
        let trigger = look
            .text(12., 1.5)
            .id("welcome-language")
            .w(px(190.))
            .min_h(px(32.))
            .px(px(10.))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(10.))
            .border_1()
            .border_color(look.line)
            .bg(look.card)
            .child(
                icon(cx, "interface-language")
                    .size(px(14.))
                    .text_color(look.text),
            )
            .child(div().flex_1().min_w_0().truncate().child(selected))
            .child(icon(cx, "chevronDown").size(px(12.)).text_color(look.text))
            // The press outside the list closes it; this one is answered by the click.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(selection::anchor_tracker(self.menu_anchor.clone()));
        look.header()
            .child(brand::logo(26.))
            .child(
                div()
                    .flex()
                    .font_family(typography::RETRO)
                    .text_size(px(name))
                    .line_height(px(32.))
                    .child("Peli")
                    .child(div().text_color(look.accent).child("Games")),
            )
            .child(
                look.text(12.48, 1.4)
                    .px(px(9.))
                    .py(px(5.))
                    .rounded_full()
                    .border_1()
                    .border_color(look.line)
                    .text_color(look.muted)
                    .child(i18n.section("ui-welcome-modal", "getting_started")),
            )
            .child(div().flex_1())
            .child(self.controls.add(
                "welcome-language",
                trigger,
                10.,
                !self.appimage.read(cx).installing(),
                window,
                cx,
                |tour, _, cx| {
                    tour.languages = !tour.languages;
                    cx.notify();
                },
            ))
    }

    /// Last in the dialog, over the header and the body.
    fn language_menu(
        &self,
        i18n: &Translations,
        language: &str,
        look: Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let anchor = self.menu_anchor.get();
        let options = languages(i18n).map(|(id, label)| {
            let control = self.controls.add(
                format!("welcome-language-{id}"),
                div().id(id).flex(),
                8.,
                true,
                window,
                cx,
                move |tour, _, cx| tour.select_language(id, cx),
            );
            selection::compact_option(control, label, id == language, look.scale, cx)
        });
        selection::compact_surface(
            cx,
            "welcome-languages".into(),
            f32::from(anchor.size.width).max(190.),
        )
        .debug_selector(|| "welcome-languages".into())
        .absolute()
        .top(px(56.))
        .right(px(24.))
        .children(options)
    }

    fn footer(
        &self,
        i18n: &Translations,
        look: Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let text = |key| i18n.section("ui-welcome-modal", key);
        let idle = !self.appimage.read(cx).installing();
        let count = self.slides(cx).len();
        let last = self.step + 1 == count;
        let skip = self.controls.add(
            "welcome-skip",
            look.text(12., 1.5)
                .id("welcome-skip")
                .px(px(8.))
                .py(px(6.))
                .rounded(px(7.))
                .border_1()
                .border_color(transparent_black())
                .text_color(look.muted)
                .when(idle, |d| {
                    d.hover(|d| {
                        d.bg(look.accent.opacity(0.12))
                            .border_color(look.accent.opacity(0.3))
                            .text_color(look.accent_light)
                    })
                })
                .child(text("explore_on_my_own")),
            7.,
            idle,
            window,
            cx,
            |tour, _, cx| tour.close(Event::Started, cx),
        );
        let steps = (0..count).map(|step| {
            let current = step == self.step;
            self.controls.add(
                format!("welcome-step-{step}"),
                div()
                    .id(("welcome-step", step))
                    .w(px(if current { 28. } else { 22. }))
                    .h(px(26.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .w(px(if current { 23. } else { 7. }))
                            .h(px(7.))
                            .rounded_full()
                            .bg(look.accent.opacity(if current { 1. } else { 0.25 })),
                    ),
                6.,
                idle,
                window,
                cx,
                move |tour, _, cx| tour.go_to(step, cx),
            )
        });
        let button = |id, primary, enabled, label, act: fn(&mut Self, &mut Context<Self>)| {
            self.controls.add(
                id,
                look.button(id, primary)
                    .when(enabled, |d| d.hover(look.button_hover()))
                    .child(label),
                11.,
                enabled,
                window,
                cx,
                move |tour, _, cx| act(tour, cx),
            )
        };
        look.footer()
            .justify_between()
            .child(skip)
            .child(div().flex().gap(px(7.)).children(steps))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .child(
                        look.text(11., 1.5)
                            .mr(px(5.))
                            .text_color(look.muted)
                            .child(format!("{} / {count}", self.step + 1)),
                    )
                    .child(button(
                        "welcome-back",
                        false,
                        idle && self.step > 0,
                        text("back"),
                        |tour, cx| tour.go_to(tour.step.saturating_sub(1), cx),
                    ))
                    .child(button(
                        "welcome-next",
                        true,
                        idle,
                        text(if last { "get_started" } else { "next" }),
                        Self::next,
                    )),
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn slide_view(
        &self,
        slide: Slide,
        i18n: &Translations,
        picture: Option<std::sync::Arc<RenderImage>>,
        width: f32,
        look: Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let short = window.viewport_size().height <= px(700.);
        let still = palette(cx).performance;
        let (text_width, picture_width) = columns(width);
        let (top, bottom) = match slide {
            Slide::AppImage => (20., 20.),
            _ if short => (20., 18.),
            _ => (26., 22.),
        };
        let page = div()
            .relative()
            .min_h(px(if short { 340. } else { 440. }))
            .px(px(PADDING))
            .pt(px(top))
            .pb(px(bottom))
            .flex()
            .items_center()
            .gap(px(GAP))
            .child(
                self.copy(slide, slide.content(i18n), i18n, look, window, cx)
                    .w(px(text_width)),
            )
            .child(self.figure(slide, i18n, picture, picture_width, still, look));
        div()
            .id("welcome-body")
            .debug_selector(move || format!("welcome-slide-{}", slide.id()))
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(if still {
                page.into_any_element()
            } else {
                // `welcome-reveal`; a new step has a new animation.
                page.with_animation(
                    slide.id(),
                    Animation::new(REVEAL).with_easing(ease_out_quint()),
                    |page, shown| page.opacity(shown).top(px(6. * (1. - shown))),
                )
                .into_any_element()
            })
    }

    fn copy(
        &self,
        slide: Slide,
        content: Content,
        i18n: &Translations,
        look: Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let appimage = slide == Slide::AppImage;
        let short = window.viewport_size().height <= px(700.);
        let idle = !self.appimage.read(cx).installing();
        let title = if appimage {
            30. * look.scale
        } else if short {
            30.4 * look.scale
        } else {
            (f32::from(window.viewport_size().width) * 0.028 * look.scale)
                .clamp(27. * look.scale, 38. * look.scale)
        };
        // Description size and line, its margin, points gap, line and margin.
        let (size, line, below, gap, point_line, points_below) = if appimage {
            (13., 1.5, 12., 8., 1.45, 12.)
        } else if short {
            (14., 1.6, 18., 8., 1.55, 16.)
        } else {
            (14., 1.6, 18., 10., 1.55, 20.)
        };
        let points = content.points.map(|point| {
            div()
                .flex()
                .gap(px(10.))
                .child(
                    div()
                        .mt(look.px(12. * point_line / 2.) - px(2.5))
                        .size(px(5.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(look.accent),
                )
                .child(div().flex_1().min_w_0().child(point))
        });
        let shortcut = content.action.map(|(label, destination)| {
            div().flex().child(
                self.controls.add(
                    "welcome-shortcut",
                    look.button("welcome-shortcut", false)
                        .gap(px(12.))
                        .py(px(10.))
                        .when(idle, |d| d.hover(look.button_hover()))
                        .child(label)
                        .child(icon(cx, "folderSearch").size(px(17.)).text_color(look.text)),
                    11.,
                    idle,
                    window,
                    cx,
                    move |tour, _, cx| tour.close(Event::Left(destination), cx),
                ),
            )
        });
        let matrix = (slide == Slide::Community).then(|| {
            let label = i18n.section("ui-welcome-modal", "explore_matrix_chat");
            div().flex().pt(px(12.)).child(
                self.controls.add(
                    "welcome-matrix",
                    look.text(13.3, 1.2)
                        .id("welcome-matrix")
                        .underline()
                        .text_color(look.accent_light)
                        .child(format!("{label} ↗")),
                    4.,
                    idle,
                    window,
                    cx,
                    |tour, _, cx| tour.close(Event::Left(super::Destination::Matrix), cx),
                ),
            )
        });
        div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(
                look.text(10., 1.5)
                    .font_weight(FontWeight::BOLD)
                    .text_color(look.accent)
                    .child(spaced(&content.eyebrow, 1.2 * look.scale)),
            )
            .child(
                div()
                    .mt(px(if appimage { 10. } else { 12. }))
                    .mb(px(if appimage { 12. } else { 16. }))
                    .text_size(px(title))
                    .line_height(px(title * 1.15))
                    .font_weight(FontWeight::BOLD)
                    .child(content.title),
            )
            .child(
                look.text(size, line)
                    .mb(px(below))
                    .text_color(look.muted)
                    .child(content.description),
            )
            .child(
                look.text(12., point_line)
                    .mb(px(points_below))
                    .flex()
                    .flex_col()
                    .gap(px(gap))
                    .children(points),
            )
            .when(appimage, |d| {
                d.child(self.install_box(i18n, idle, look, window, cx))
            })
            .children(shortcut)
            .children(matrix)
            .children(
                self.appimage
                    .read(cx)
                    .error()
                    .map(|error| look.error(error.into())),
            )
    }

    fn install_box(
        &self,
        i18n: &Translations,
        idle: bool,
        look: Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let target = self.appimage.read(cx).offer().unwrap_or_default().to_owned();
        let label = i18n.section("welcome", if idle { "installButton" } else { "installing" });
        look.text(12., 1.5)
            .mb(px(12.))
            .p(px(12.))
            .flex()
            .items_center()
            .gap(px(12.))
            .rounded(px(14.))
            .border_1()
            .border_color(look.line)
            .bg(look.card)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(i18n.section("ui-welcome-modal", "installation_folder")),
                    )
                    .child(look.text(11., 1.5).text_color(look.muted).child(target)),
            )
            .child(self.controls.add(
                "welcome-install",
                look.button("welcome-install", true)
                    .when(idle, |d| d.hover(look.button_hover()))
                    .child(icon(cx, "download").size(px(16.)).text_color(look.text))
                    .child(label),
                11.,
                idle,
                window,
                cx,
                |tour, _, cx| tour.appimage.update(cx, |appimage, cx| appimage.install(cx)),
            ))
    }

    fn figure(
        &self,
        slide: Slide,
        i18n: &Translations,
        picture: Option<std::sync::Arc<RenderImage>>,
        width: f32,
        still: bool,
        look: Look,
    ) -> Div {
        let height = art::height(slide, width);
        let screens = div()
            .relative()
            .w(px(width))
            .h(px(height))
            .children(picture.map(|picture| img(picture).w(px(width)).h(px(height))));
        div()
            .relative()
            .flex_shrink_0()
            .w(px(width))
            .child(
                div()
                    .absolute()
                    .left(px(width * 0.12))
                    .right(px(width * 0.12))
                    .bottom(px(24.))
                    .h(px(22.))
                    .shadow(vec![BoxShadow {
                        color: look.accent.opacity(0.15),
                        offset: Point::default(),
                        blur_radius: px(44.),
                        spread_radius: px(0.),
                    }]),
            )
            .child(if still {
                screens.into_any_element()
            } else {
                // `welcome-float`.
                screens
                    .with_animation(
                        "welcome-float",
                        Animation::new(FLOAT).repeat().with_easing(|time| {
                            (1. - (time * std::f32::consts::TAU).cos()) / 2.
                        }),
                        |screens, lift| screens.top(px(-5. * lift)),
                    )
                    .into_any_element()
            })
            .child(
                look.text(10., 1.5)
                    .w_full()
                    .mt(px(2.))
                    .text_center()
                    .text_color(look.muted)
                    .child(i18n.section(
                        "ui-welcome-modal",
                        "interface_screenshots_demonstration_data",
                    )),
            )
    }
}
