//! CSS background-image/filter + --modern-shade, rasterized once per asset/size.
use super::*;
use crate::screens::library::artwork;
use std::path::PathBuf;
#[derive(Clone, Hash, PartialEq, Eq)]
struct Source {
    path: PathBuf,
    width: u32,
    height: u32,
    sharp: bool,
}
/// The last ones that were seen, from the oldest. One can fade while the next one appears.
#[derive(Default)]
struct Seen(Vec<Source>);
impl Global for Seen {}
const KEPT: usize = 3;

impl Source {
    fn load(&self, window: &mut Window, cx: &mut App) -> Option<<Backdrop as Asset>::Output> {
        let seen = &mut cx.default_global::<Seen>().0;
        if seen.last() != Some(self) {
            seen.retain(|other| other != self);
            seen.push(self.clone());
            if seen.len() > KEPT {
                let old = seen.remove(0);
                let picture = window.use_asset::<Backdrop>(&old, cx);
                cx.remove_asset::<Backdrop>(&old);
                if let Some(Ok(picture)) = picture {
                    cx.drop_image(picture, Some(window));
                }
            }
        }
        window.use_asset::<Backdrop>(self, cx)
    }
}
struct Backdrop;
impl Asset for Backdrop {
    type Source = Source;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;
    fn load(
        source: Source,
        _: &mut App,
    ) -> impl std::future::Future<Output = Self::Output> + Send + 'static {
        async move {
            let picture = artwork::read_picture(&source.path, source.sharp)?;
            let pixels = backdrop_pixels(picture, source.width, source.height, source.sharp);
            Ok(Arc::new(RenderImage::new(smallvec::smallvec![
                image::Frame::new(pixels)
            ])))
        }
    }
}
// Keep source detail instead of magnifying a 480px thumbnail across the modal.
// The cap bounds texture memory; smaller artwork is never enlarged on the CPU.
fn backdrop_pixels(
    decoded: image::DynamicImage,
    width: u32,
    height: u32,
    sharp: bool,
) -> image::RgbaImage {
    let decoded = if decoded.width() > width || decoded.height() > height {
        decoded.resize(width, height, image::imageops::FilterType::Lanczos3)
    } else {
        decoded
    };
    let mut pixels = decoded.into_rgba8();
    let saturation = if sharp { 1.2 } else { 1.25 };
    for pixel in pixels.pixels_mut() {
        let c = pixel.0;
        let luma = 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32;
        let rgb: [u8; 3] = std::array::from_fn(|i| {
            (luma + (c[i] as f32 - luma) * saturation)
                .clamp(0., 255.)
                .round() as u8
        });
        *pixel = image::Rgba([rgb[2], rgb[1], rgb[0], c[3]]);
    }
    pixels
}
/// CSS cover, background-position:center 30%, then scale about center top.
fn cover_bounds(
    panel: Bounds<Pixels>,
    height: f32,
    image: Size<DevicePixels>,
    sharp: bool,
) -> Bounds<Pixels> {
    let inset = if sharp { 0. } else { 40. };
    let zoom = if sharp { 1.04 } else { 1.08 };
    let area_w = f32::from(panel.size.width) + 2. * inset;
    let area_h = height + 2. * inset;
    let iw = image.width.0.max(1) as f32;
    let ih = image.height.0.max(1) as f32;
    let fit = (area_w / iw).max(area_h / ih);
    let w = iw * fit;
    let h = ih * fit;
    let x = -inset + area_w * 0.5 + ((area_w - w) * 0.5 - area_w * 0.5) * zoom;
    let y = -inset + (area_h - h) * 0.3 * zoom;
    Bounds::new(
        panel.origin + point(px(x), px(y)),
        size(px(w * zoom), px(h * zoom)),
    )
}
pub(super) fn background(game: &LibraryGame, light: bool) -> Option<AnyElement> {
    let (cover, banner) = (artwork::available(&game.info.cover_url), artwork::available(&game.banner_url));
    let generic = || cover.is_none().then(|| artwork::generic_source(&game.info.name));
    background_with_height(
        cover,
        banner.or_else(generic),
        light,
        |height, _| height,
    )
}

/// The installation draft still animates its dynamically sized artwork.
pub(crate) fn background_artwork(
    cover: Option<&str>,
    banner: Option<&str>,
    light: bool,
    height: Rc<std::cell::RefCell<artwork_motion::Height>>,
    epoch: std::time::Instant,
    reduced: bool,
) -> Option<AnyElement> {
    background_with_height(cover, banner, light, move |target, window| {
        let frame = height.borrow_mut().sample(target, epoch.elapsed().as_secs_f64(), reduced);
        if frame.moving {
            window.request_animation_frame();
        }
        frame.height
    })
}

fn background_with_height(
    cover: Option<&str>,
    banner: Option<&str>,
    light: bool,
    artwork_height: impl Fn(f32, &mut Window) -> f32 + 'static,
) -> Option<AnyElement> {
    let (path, sharp) = banner
        .and_then(artwork::cached_local_artwork_path)
        .map(|p| (p, true))
        .or_else(|| cover
            .and_then(artwork::cached_local_artwork_path)
            .map(|p| (p, false)))?;
    let (target_w, target_h) = (2560, 2560);
    let source = Source {
        path,
        width: target_w,
        height: target_h,
        sharp,
    };
    Some(
        canvas(
            move |bounds, window, cx| {
                let height = artwork_height(f32::from(bounds.size.height), window);
                // Image identity and raster dimensions do not depend on the animated
                // height: keep its GPU texture instead of decoding/blur per frame.
                (height, source.load(window, cx))
            },
            move |bounds, (height, image), window, _| {
                // Crop overflow while preserving the image aspect ratio.
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    // One primitive: apply the veil before opacity and corner
                    // coverage, so no unshaded frame or uncovered edge exists.
                    if let Some(Ok(image)) = image {
                        let painted = cover_bounds(bounds, height, image.size(0), sharp);
                        if let Err(error) = window.paint_shaded_image_in_rounded_viewport(
                            painted,
                            bounds,
                            Corners::all(px(23.)),
                            image,
                            0,
                            light,
                        ) {
                            eprintln!("Details artwork: {error}");
                        }

                    }
                });
            },
        )
        .absolute()
        .inset_0()
        .size_full()
        .into_any_element(),
    )
}

/// Final modern.css rule: 42% of --modern-overlay, rather than the white card.
pub(crate) fn panel_background(colors: crate::widgets::theme::Palette) -> Rgba {
    if colors.opaque || colors.performance {
        return colors.card;
    }
    let mut color = colors.overlay;
    color.a *= 0.42;
    color
}
pub(super) fn panel_blur(cx: &App) -> f32 {
    palette(cx).panel_blur
}

#[cfg(test)]
mod surface_tests {
    use super::panel_background;
    use crate::widgets::theme::Palette;
    use gpui::rgb;
    use peligames_desktop::interface::{Appearance, Preferences};
    #[test]
    fn final_css_panel_rule_uses_dark_overlay_instead_of_white_card() {
        let c = Palette::from_preferences(&Preferences::default(), None);
        let panel = panel_background(c);
        assert!((panel.a - (199. / 255.) * 0.42).abs() < 0.001);
        assert!((panel.r - 20. / 255.).abs() < 0.001);
        let opaque = Palette::from_preferences(
            &Preferences {
                windows: 100,
                ..Default::default()
            },
            None,
        );
        assert_eq!(panel_background(opaque), rgb(0x1b1c25));
        let light = Palette::from_preferences(
            &Preferences {
                appearance: Appearance::Light,
                windows: 100,
                ..Default::default()
            },
            None,
        );
        assert_eq!(panel_background(light), rgb(0xf2f3f8));
    }
}

#[cfg(test)]
mod cover_tests {
    use super::cover_bounds;
    use gpui::{Bounds, DevicePixels, point, px, size};
    #[test]
    fn cover_keeps_banner_and_portrait_proportions_through_resize() {
        for sharp in [true, false] {
            for (w, h) in [(1920, 768), (600, 900)] {
                let image = size(DevicePixels(w), DevicePixels(h));
                for height in [420., 600., 800., 1000.] {
                    let panel = Bounds::new(point(px(20.), px(30.)), size(px(1200.), px(height)));
                    let fitted = cover_bounds(panel, height, image, sharp);
                    let ratio = f32::from(fitted.size.width) / f32::from(fitted.size.height);
                    assert!((ratio - w as f32 / h as f32).abs() < 0.0001);
                    assert!(fitted.left() <= panel.left() && fitted.right() >= panel.right());
                    assert!(fitted.top() <= panel.top() && fitted.bottom() >= panel.bottom());
                }
            }
        }
    }
    #[test]
    fn landscape_crops_center_and_thirty_percent_vertically_before_zoom() {
        let panel = Bounds::new(point(px(0.), px(0.)), size(px(1200.), px(500.)));
        let fitted = cover_bounds(
            panel,
            500.,
            size(DevicePixels(1920), DevicePixels(1080)),
            true,
        );
        assert!((f32::from(fitted.size.width) - 1248.).abs() < 0.01);
        assert!((f32::from(fitted.origin.x) + 24.).abs() < 0.01);
        assert!((f32::from(fitted.origin.y) + 54.6).abs() < 0.01);
    }
}

#[cfg(test)]
mod sharpness_tests {
    use super::backdrop_pixels;
    #[test]
    fn background_keeps_native_edges_and_never_blurs_portrait_or_banner() {
        // One-pixel stripes disappear if first reduced to a thumbnail or blurred.
        for sharp in [true, false] {
            let original = image::RgbaImage::from_fn(1920, 1080, |x, _| {
                let v = if x % 2 == 0 { 255 } else { 0 };
                image::Rgba([v, v, v, 255])
            });
            let result = backdrop_pixels(original.into(), 2560, 2560, sharp);
            assert_eq!(result.dimensions(), (1920, 1080));
            assert_eq!(result.get_pixel(960, 540).0, [255, 255, 255, 255]);
            assert_eq!(result.get_pixel(961, 540).0, [0, 0, 0, 255]);
        }
        let small = image::RgbaImage::new(32, 48);
        assert_eq!(
            backdrop_pixels(small.into(), 2560, 2560, true).dimensions(),
            (32, 48)
        );
        let large = image::RgbaImage::new(3000, 1000);
        assert_eq!(
            backdrop_pixels(large.into(), 2560, 2560, true).dimensions(),
            (2560, 853)
        );
    }
}
