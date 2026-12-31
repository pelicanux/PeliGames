//! The drawings of the launcher. What is an object is solid and fades towards the bottom, which is in
//! the drawing itself; arrows, marks and what is empty on purpose are lines.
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

/// The slot of an icon of the dock. The size of the slot stays while the drawing grows.
fn nav_slot() -> Div {
    div().relative().size(px(32.)).flex_shrink_0().flex().items_center().justify_center()
}

pub fn nav_icon(cx: &App, name: &str, ink: Hsla, scale: f32, rotation: f32) -> Div {
    let size_of_icon = if name == "collapse" { 18. } else { 23. };
    nav_slot().child(icon(cx, name).size(px(size_of_icon)).text_color(ink).with_transformation(
        Transformation::scale(size(scale, scale)).with_rotation(percentage(rotation / 360.)),
    ))
}

/// What the button of the shortcuts shows.
pub(crate) enum DockBrand {
    Round { light: bool },
    /// Chosen by the person.
    Picture(Arc<RenderImage>),
}

pub(crate) fn dock_brand_icon(scale: f32, brand: DockBrand) -> Div {
    nav_slot().child(match brand {
        DockBrand::Round { light } => {
            crate::widgets::brand::round_logo(light, 32. * scale).into_any_element()
        }
        DockBrand::Picture(image) => img(image)
            .size(px(32. * scale))
            .object_fit(ObjectFit::Contain)
            .flex_shrink_0()
            .into_any_element(),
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
