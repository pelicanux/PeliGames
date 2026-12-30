//! SVG artwork extracted without changing paths from ModernNavIcon/MenuIcon/MatrixIcon.
use super::palette;
use gpui::{prelude::*, *};
use std::{borrow::Cow, sync::Arc};

pub struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(super::artwork::bytes(path).map(Cow::Borrowed))
    }

    fn list(&self, prefix: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(super::artwork::ASSETS.iter()
            .filter(|(name, _)| name.starts_with(prefix))
            .map(|(name, _)| SharedString::from(*name))
            .collect())
    }
}
/// GPUI 0.2.2 Svg::paint requires an explicit style.text.color.
/// Unlike text in Div, a bare Svg does not paint using its parent's text color.
pub fn icon(cx: &App, name: &str) -> Svg {
    icon_colored(name, rgb(palette(cx).text))
}
pub fn icon_colored(name: &str, color: impl Into<Hsla>) -> Svg {
    svg()
        .path(SharedString::from(format!("{name}.svg")))
        .size(px(18.))
        .text_color(color)
}
pub fn loading_ring(cx: &App, size: Pixels, reduce_motion: bool) -> AnyElement {
    loading_ring_colored(rgb(palette(cx).accent), size, reduce_motion)
}
pub fn loading_ring_colored(
    color: impl Into<Hsla>,
    size: Pixels,
    reduce_motion: bool,
) -> AnyElement {
    let ring = icon_colored("launcher-check-ring", color).size(size);
    if reduce_motion {
        return ring.into_any_element();
    }
    ring.with_animation(
        "loading-ring",
        Animation::new(std::time::Duration::from_millis(800)).repeat(),
        |svg, t| svg.with_transformation(Transformation::rotate(percentage(t))),
    )
    .into_any_element()
}

pub fn nav_icon(
    cx: &App,
    name: &str,
    selected: bool,
    scale: f32,
    hover: f32,
    rotation: f32,
) -> Div {
    nav_badge(cx, name, selected, scale, hover, rotation, None)
}

/// What the badge of the shortcuts shows.
pub(crate) enum DockBrand {
    Round { light: bool },
    /// Chosen by the person.
    Picture(Arc<RenderImage>),
}

pub(crate) fn dock_brand_icon(
    cx: &App,
    selected: bool,
    scale: f32,
    hover: f32,
    brand: DockBrand,
) -> Div {
    nav_badge(cx, "dock-brand", selected, scale, hover, 0., Some(brand))
}

fn nav_badge(
    cx: &App,
    name: &str,
    selected: bool,
    scale: f32,
    hover: f32,
    rotation: f32,
    brand: Option<DockBrand>,
) -> Div {
    use super::category_rail::mix_hsla;

    let accent = Hsla::from(rgb(palette(cx).accent));
    let emphasis = if selected { hover.max(0.75) } else { hover };
    let low = mix_hsla(rgb(0x151821).into(), accent, 0.025 + 0.035 * emphasis);
    let high = mix_hsla(rgb(0x2b303b).into(), accent, 0.045 + 0.075 * emphasis);
    let ink = mix_hsla(accent, white(), 0.26 + 0.22 * emphasis);
    let rim = accent.opacity(0.20 + 0.43 * emphasis);

    // Keep the SVG raster and layout size stable while animating the paint transform.
    // Match the even-sized badge slot when the SVG raster snaps to device pixels.
    let glyph_size = if name == "collapse" { 18. } else { 22. };
    // Center the visible stroke bounds of the asymmetric 24-unit viewboxes.
    let vertical_offset = match name {
        "addonStore" => 0.5,
        "menu-gamepad" => -1.05,
        _ => 0.,
    };
    let svg_name = name.to_owned();
    let decoration = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let center = bounds.center();
            let extent = px(32. * scale);
            let painted = Bounds::new(
                center - point(extent / 2., extent / 2.),
                size(extent, extent),
            );
            let radius = extent / 2.;
            if emphasis > 0.01 {
                window.paint_shadows(
                    painted,
                    Corners::all(radius),
                    &[BoxShadow {
                        color: accent.opacity(0.24 * emphasis),
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(4. * scale),
                        spread_radius: px(0.),
                    }],
                );
            }
            window.paint_quad(
                fill(
                    painted,
                    linear_gradient(
                        150.,
                        linear_color_stop(high, 0.),
                        linear_color_stop(low, 1.),
                    ),
                )
                .corner_radii(radius)
                .border_widths(Edges::all(px(if selected { 1.5 } else { 1. })))
                .border_color(rim),
            );
        },
    )
    .absolute()
    .inset_0();
    div()
        .relative()
        .size(px(32.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .child(decoration)
        .map(|d| match brand {
            // It is a badge by itself.
            Some(DockBrand::Round { light }) => {
                d.child(crate::widgets::brand::round_logo(light, 32. * scale))
            }
            Some(DockBrand::Picture(image)) => d.child(
                img(image)
                    .size(px(28. * scale))
                    .object_fit(ObjectFit::Contain)
                    .flex_shrink_0(),
            ),
            None => d.child(
                icon(cx, &svg_name)
                    .size(px(glyph_size))
                    .text_color(ink)
                    .with_transformation(
                        Transformation::scale(size(scale, scale))
                            .with_translation(point(
                                px(0.),
                                px(vertical_offset * glyph_size * scale / 24.),
                            ))
                            .with_rotation(percentage(rotation / 360.)),
                    ),
            ),
        })
}

/// InstallationActionIcon: white artwork over a glossy gradient.
pub fn action_badge(name: &str, high: impl Into<Hsla>, low: impl Into<Hsla>) -> Div {
    let low = low.into();
    div()
        .relative()
        .size(px(36.))
        .flex_shrink_0()
        .rounded(px(11.))
        .bg(linear_gradient(
            150.,
            linear_color_stop(high.into(), 0.),
            linear_color_stop(low, 1.),
        ))
        .shadow(vec![BoxShadow {
            color: low,
            offset: point(px(0.), px(4.)),
            blur_radius: px(10.),
            spread_radius: px(-3.),
        }])
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h(px(18.))
                .rounded_t(px(11.))
                .border_t_1()
                .border_color(rgba(0xffffff61))
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(rgba(0xffffff47), 0.),
                    linear_color_stop(rgba(0xffffff00), 1.),
                )),
        )
        .flex()
        .items_center()
        .justify_center()
        .child(icon_colored(name, rgb(0xffffff)).size(px(19.)))
}
