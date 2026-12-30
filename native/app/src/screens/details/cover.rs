//! SelectedGameCover + useCoverTilt: same cover scene, a separate interaction surface.
use super::*;
use crate::{
    scene_bridge::{CoverSurface, paint_cover_scene},
    screens::library::{artwork::{artwork, generic_cover}, cards::platform},
};
pub(crate) fn details_cover_radius(width: f32) -> f32 {
    (width * (16. / 150.)).clamp(5., 16.)
}
/// The size of the name over the label of a generic cover, and how far from the top it is.
fn label_metrics(width: f32, height: f32, scale: f32) -> (f32, f32) {
    ((width * 0.09).clamp(8., 14.) * scale, height * 0.07)
}

/// The name over the label while the cover flies.
pub(super) fn paint_label(
    name: &str,
    rect: Bounds<Pixels>,
    scale: f32,
    window: &mut Window,
    cx: &mut App,
) {
    let (width, height) = (f32::from(rect.size.width), f32::from(rect.size.height));
    let (letters, top) = label_metrics(width, height, scale);
    let inset = px(width * peligames_scene::LABEL_INSET);
    let mut font = window.text_style().font();
    font.weight = FontWeight::BOLD;
    let run = TextRun {
        len: name.len(),
        font,
        color: white(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(name.to_owned().into(), px(letters), &[run], None);
    let origin = rect.origin + point(inset, px(top));
    let line_height = window.text_style().line_height.to_pixels(px(letters).into(), window.rem_size());
    let bounds = Bounds::new(origin, size(rect.size.width - inset * 2., line_height));
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        let _ = line.paint(origin, line_height, window, cx);
    });
}

impl Shell {
    pub(super) fn game_details_cover(
        &self,
        game: &LibraryGame,
        index: Option<usize>,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let anchor = self.details_runtime.anchor_cell("details-cover");
        let pointer_bounds = anchor.clone();
        let hidden = self.is_details_cover_hidden(game);
        let live = index
            .filter(|_| self.preferences.cover_tilt && !self.preferences.reduce_motion)
            .and_then(|index| self.scene.frame(index, CoverSurface::Details));
        let active = live.is_some();
        let pose = live.as_ref().map(|(_, pose)| *pose).unwrap_or_default();
        let radius = details_cover_radius(width);
        let (badge_x, badge_y) = pose.project_offset(width / 2. - 14., height / 2. - 14.);
        let artwork = artwork(game.info.cover_url.as_deref(), radius, width, height, false);
        let generic = artwork.is_none();
        div()
            .id("details-cover")
            .debug_selector(|| "details-cover".into())
            .relative()
            .w(px(width))
            .h(px(height))
            .flex_shrink_0()
            .rounded(px(radius))
            .when(!active, |d| {
                d.bg(rgb(0x27244d))
                    .shadow(vec![BoxShadow {
                        color: rgba(0x0000008c).into(),
                        offset: point(px(0.), px(16.)),
                        blur_radius: px(40.),
                        spread_radius: px(0.),
                    }])
                    .children(artwork)
                    .when(generic, |d| d.children(generic_cover(&game.info.name, px(radius))))
            })
            .when(hidden, |d| d.opacity(0.))

            .child(
                canvas(
                    move |rect, _, _| anchor.set(rect),
                    move |rect, _, window, _| {
                        if let Some((image, _)) = live {
                            paint_cover_scene(window, rect, image);
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .when(generic, |d| {
                let inset = width * peligames_scene::LABEL_INSET;
                let (letters, top) = label_metrics(width, height, self.preferences.scale);
                let (dx, dy) = pose.project_offset(0., top - height / 2.);
                d.child(
                    div()
                        .absolute()
                        .top(px(top + dy))
                        .left(px(inset + dx))
                        .right(px(inset - dx))
                        .truncate()
                        .text_color(white())
                        .text_size(px(letters))
                        .font_weight(FontWeight::BOLD)
                        .child(game.info.name.clone()),
                )
            })
            .when(width >= 72. * self.preferences.scale, |d| {
                d.child(
                    div()
                        .absolute()
                        .size_full()
                        .left(px(badge_x))
                        .top(px(badge_y))
                        .children(platform(
                            game,
                            6. * self.preferences.scale,
                            self.preferences.scale,
                            false,
                            cx,
                        )),
                )
            })
            .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                if !hidden && let Some(index) = index {
                    s.request_details_cover(index, e.position, pointer_bounds.get(), cx);
                }
            }))
            .on_hover(cx.listener(move |s, over: &bool, _, cx| {
                if !*over
                    && s.scene.surface == CoverSurface::Details
                    && let Some(index) = index
                {
                    s.leave_cover(index, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    if let Some(index) = index {
                        s.open_library_context(index, false, e.position, w, cx);
                        cx.stop_propagation();
                    }
                }),
            )
            .into_any_element()
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests {
    use crate::{navigation::Route, scene_bridge::CoverSurface, state::Shell};
    use gpui::{Modifiers, TestAppContext, point, px, size};
    #[gpui::test]
    fn details_cover_keeps_tilt_and_uses_its_own_bounds_without_library_buttons(
        cx: &mut TestAppContext,
    ) {
        let (root, host) = super::super::tests::fixture("details-tilt");
        let image = root.join("cover.png");
        image::RgbaImage::from_pixel(32, 48, image::Rgba([90, 120, 180, 255]))
            .save(&image)
            .unwrap();
        let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
        cx.simulate_resize(size(px(1200.), px(1000.)));
        cx.update(|w, _| w.activate_window());
        view.update(cx, |s, cx| {
            s.games[0].info.cover_url = Some(image.to_string_lossy().into_owned());
            s.library_runtime.loaded = true;
            s.preferences.cover_tilt = true;
            s.preferences.reduce_motion = false;
            s.route = Route::Game(0);
            // Hold the GPU job: this checks pointer-to-scene wiring without
            // constructing a GPU device in a UI fixture.
            s.scene.in_flight = true;
            cx.notify();
        });
        cx.run_until_parked();
        let cover = cx.debug_bounds("details-cover").unwrap();
        cx.simulate_mouse_move(
            point(
                cover.left() + cover.size.width * 0.8,
                cover.top() + cover.size.height * 0.25,
            ),
            None,
            Modifiers::default(),
        );
        cx.run_until_parked();
        cx.update(|_, cx| {
            let scene = &view.read(cx).scene;
            assert!(scene.surface == CoverSurface::Details);
            assert_eq!(scene.active, Some(0));
            assert!(scene.target_pose.horizontal > 0. && scene.target_pose.vertical < 0.);
            let card_w = f32::from(cover.size.width);
            assert!((scene.active_appearance.card_width - card_w).abs() < 1.);
            assert!(
                (scene.active_appearance.corner_fractions[0]
                    - super::details_cover_radius(card_w) / card_w)
                    .abs()
                    < 0.001
            );
            assert_eq!(super::details_cover_radius(150.), 16.);
            assert!((super::details_cover_radius(108.) - 11.52).abs() < 0.05);
            assert!((super::details_cover_radius(52.) - 5.5467).abs() < 0.05);
            assert_eq!(
                scene.active_appearance.platform,
                peligames_scene::CoverPlatform::None,
                "details must not inherit the library platform overlay"
            );
        });
        cx.simulate_mouse_move(point(px(1100.), px(22.)), None, Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            let scene = &view.read(cx).scene;
            assert_eq!(scene.hovered, None);
            assert_eq!(scene.target_pose, peligames_scene::CoverPose::default());
        });
        let _ = std::fs::remove_dir_all(root);
    }
}
