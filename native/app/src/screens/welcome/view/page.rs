//! The current step: its texts and buttons on the left, its screenshots on the right.
use super::{GAP, PADDING, columns};
use crate::{
    i18n::Translations,
    screens::welcome::{Destination, Event, Slide, Tour, art, slides::Content},
    widgets::{
        dialog::modern::Look, icons::icon, motion::whole_pixel, palette, typography::spaced,
    },
};
use gpui::{prelude::*, *};
use std::{sync::Arc, time::Duration};

const REVEAL: Duration = Duration::from_millis(300);
const FLOAT: Duration = Duration::from_secs(6);

impl Tour {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn slide_view(
        &self,
        slide: Slide,
        i18n: &Translations,
        picture: Option<Arc<RenderImage>>,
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
                    |tour, _, cx| tour.close(Event::Left(Destination::Matrix), cx),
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
        picture: Option<Arc<RenderImage>>,
        width: f32,
        still: bool,
        look: Look,
    ) -> Div {
        let height = art::height(slide, width);
        let screens = div().relative().w(px(width)).h(px(height));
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
                screens
                    .children(picture.map(|picture| img(picture).w(px(width)).h(px(height))))
                    .into_any_element()
            } else {
                // `welcome-float`. Layout only has whole pixels, too coarse for this movement.
                screens
                    .with_animation(
                        "welcome-float",
                        Animation::new(FLOAT).repeat().with_easing(|time| {
                            (1. - (time * std::f32::consts::TAU).cos()) / 2.
                        }),
                        move |screens, lift| {
                            screens.children(picture.clone().map(|picture| lifted(picture, lift)))
                        },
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

/// The picture in its own size, `lift` (0 to 1) of the way up. Both ends are on whole device
/// pixels, where it is as sharp as at rest.
fn lifted(picture: Arc<RenderImage>, lift: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let device = window.scale_factor();
            let whole = |value| whole_pixel(value, device);
            let mut size = picture.size(0).map(|side| px(side.0 as f32 / device));
            // A picture made for another width is stretched until the new one is ready.
            if (size.width - bounds.size.width).abs() > px(1.) {
                size = bounds.size;
            }
            let origin = bounds.origin.map(whole) - point(px(0.), whole(px(5.)) * lift);
            let place = Bounds::new(origin, size);
            let _ = window.paint_image_unsnapped(place, place, Corners::default(), picture, 0, false);
        },
    )
    .size_full()
}
