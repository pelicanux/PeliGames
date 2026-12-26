//! Glass material shared by the dock and its menus.
use crate::widgets::theme::Palette;
use gpui::{prelude::*, *};

pub(in crate::screens) fn surface(
    frame: Stateful<Div>,
    colors: Palette,
    windows: u8,
) -> Stateful<Div> {
    if colors.performance || colors.opaque {
        frame.bg(rgb(colors.surface))
    } else {
        frame
            .bg(colors.overlay)
            .backdrop_blur(px(26. * f32::from(windows) / 50.))
            .backdrop_saturation(1.6)
    }
}

pub(super) fn panel(frame: Stateful<Div>, colors: Palette, windows: u8) -> Stateful<Div> {
    let accent = Hsla::from(rgb(colors.accent));
    surface(frame, colors, windows)
        .rounded(px(17.))
        .border_color(tile_border(colors).blend(accent.opacity(0.20)))
        .shadow(vec![shadow(rgba(0x0000004d).into(), 0., 8., 22.)])
}

pub(super) fn tile_fill(colors: Palette, strength: f32) -> Background {
    let surface = Hsla::from(rgb(colors.surface));
    let accent = Hsla::from(rgb(colors.accent));
    let top = surface
        .blend(white().opacity(if colors.light { 0.30 } else { 0.065 }))
        .blend(accent.opacity(strength * 0.13));
    let bottom = surface.blend(accent.opacity(0.01 + strength * 0.07));
    let translucency = if colors.opaque || colors.performance {
        1.
    } else {
        if colors.light { 0.66 } else { 0.40 }
    };
    linear_gradient(
        162.,
        linear_color_stop(top.opacity(translucency), 0.),
        linear_color_stop(bottom.opacity(translucency), 1.),
    )
}

pub(super) fn shadow(color: Hsla, x: f32, y: f32, blur: f32) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(x), px(y)),
        blur_radius: px(blur),
        spread_radius: px(0.),
    }
}

pub(super) fn accent_rim(colors: Palette) -> Hsla {
    let accent = Hsla::from(rgb(colors.accent));
    if colors.light {
        accent.opacity(0.58)
    } else {
        accent.blend(white().opacity(0.12)).opacity(0.65)
    }
}

pub(super) fn tile_border(colors: Palette) -> Hsla {
    if colors.light {
        Hsla::from(rgb(colors.accent)).opacity(0.17)
    } else {
        white().opacity(0.11)
    }
}

pub(super) fn accent_fill(colors: Palette, strength: f32) -> Background {
    let surface = Hsla::from(rgb(colors.surface));
    let accent = Hsla::from(rgb(colors.accent));
    let top = surface.blend(accent.opacity(strength));
    let bottom = surface.blend(accent.opacity(strength * 0.50));
    linear_gradient(
        155.,
        linear_color_stop(top, 0.),
        linear_color_stop(bottom, 1.),
    )
}
