//! An old television is turned on, looks for the channel and finds the logo.
use super::stage::{LOGO, STRIPES, Stage, arrive, ink, part, pop, words};
use crate::widgets::brand;
use gpui::{prelude::*, *};

/// The points of the static, across the screen.
const STATIC: f32 = 64.;
/// How many points the logo has while the channel gets better.
const SHARPER: [u32; 3] = [12, 22, 40];

pub fn draw(stage: Stage, channel: String) -> Vec<AnyElement> {
    let (width, height) = (stage.width, stage.height);
    // First a line and then the whole glass.
    let across = arrive(part(stage.time, 0.1, 0.22));
    let open = arrive(part(stage.time, 0.2, 0.42));
    let seen = (height * open).max(stage.of(4.));
    let tune = stage.after(-0.3, 0.25);
    let glass = stage.paint(width / STATIC, move |pen, stage| {
        let area = Bounds::new(
            pen.origin + point(px(width * (1. - across) / 2.), px((height - seen) / 2.)),
            size(px(width * across), px(seen)),
        );
        let hot = 1. - open;
        let blue = ink(0x0e1740).blend(white().opacity(hot));
        pen.window.paint_quad(fill(area, blue));
        let snow = (1. - tune) * open;
        if snow > 0. {
            let rows = (height / width * STATIC).ceil() as usize;
            let frame = (stage.time * 30.) as usize;
            // Only over the glass that is already lit.
            let dark = ((1. - open) * rows as f32 / 2.).ceil() as usize;
            for index in dark * STATIC as usize..(rows - dark) * STATIC as usize {
                // Mixed bits, since anything simpler shows a pattern.
                let mut mixed = (index + frame * 7919) as u32;
                mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x85eb_ca6b);
                mixed = (mixed ^ (mixed >> 13)).wrapping_mul(0xc2b2_ae35);
                let light = (mixed >> 24) as f32 / 255.;
                if light > 0.45 {
                    let (x, y) = (index % STATIC as usize, index / STATIC as usize);
                    let color = white().opacity((light - 0.3) * snow);
                    pen.spot(x as f32, y as f32, 1., 1., color);
                }
            }
        }
    });
    let found = stage.after(-0.15, 0.);
    let logo = stage.of(LOGO);
    let better = stage.after(-0.15, 0.3);
    let picture = match SHARPER.get((better * SHARPER.len() as f32) as usize) {
        Some(points) => brand::pixel_logo(logo, *points),
        None => brand::logo(logo),
    };
    // Ready before it is seen: drawing the sharp one takes longer than a frame.
    let ready = brand::logo(logo).absolute().opacity(0.);
    let trembles = (1. - stage.after(0., 0.45)) * 14. * (stage.time * 90.).sin().abs();
    let brand = stage.signed(0.46, (found, found), picture, trembles);
    let bars = arrive(stage.after(0.35, 0.75));
    let strip = div()
        .absolute()
        .top(px(height * 0.76))
        .left(px((width - stage.of(360.) * bars) / 2.))
        .w(px(stage.of(360.) * bars))
        .h(px(stage.of(10.)))
        .flex()
        .children(STRIPES.map(|color| div().flex_1().h_full().bg(rgb(color))));
    let channel = words(channel, stage.of(44.), ink(0x59ff8a))
        .top(px(stage.of(44.)))
        .right(px(stage.of(64.)))
        .opacity(part(stage.time, 0.45, 0.5) * (1. - stage.after(1.1, 1.25)));
    let lines = stage.paint(stage.of(1.), move |pen, stage| {
        // The lines of the picture, and one of light that goes down.
        let step = 4.;
        for row in 0..(stage.height / stage.scale / step) as usize {
            let whole = stage.width / stage.scale;
            pen.spot(0., row as f32 * step, whole, 1.5, black().opacity(0.28));
        }
        let down = (stage.time * 0.45).fract() * stage.height / stage.scale;
        pen.spot(0., down, stage.width / stage.scale, 70., white().opacity(0.025));
        // The edge of the tube.
        let edge = stage.of(26.);
        let whole = Bounds::new(pen.origin, size(px(stage.width), px(stage.height)));
        pen.window.paint_quad(quad(
            whole.dilate(px(edge * 3.)),
            px(edge * 6.),
            transparent_black(),
            px(edge * 3.5),
            ink(0x05060d),
            BorderStyle::Solid,
        ));
    });
    let brand = brand.mt(px((1. - pop(found)) * stage.of(20.)));
    vec![
        ready.into_any_element(),
        glass,
        brand.into_any_element(),
        strip.into_any_element(),
        channel.into_any_element(),
        lines,
    ]
}
