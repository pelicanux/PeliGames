//! A cartridge comes down into the console, which turns on.
use super::stage::{LOGO, STRIPES, Stage, arrive, ink, part, pop};
use crate::{
    screens::library::console::{Lights, POINTS, Pen, SLOT, paint_console},
    widgets::{brand, palette},
};
use gpui::{prelude::*, *};

/// The side of a point of the drawing.
const POINT: f32 = 5.5;
/// The cartridge, in points, and how much of it goes into the console.
const CARTRIDGE: (f32, f32) = (44., 46.);
const INSIDE: f32 = 12.;
/// Where the logo is over its label, and its side.
const LABEL: (f32, f32, f32) = (13., 9., 18.);
/// Where the console ends, as a part of the height.
const TABLE: f32 = 0.93;

pub fn draw(stage: Stage, cx: &App) -> Vec<AnyElement> {
    let side = stage.of(POINT);
    let accent = Hsla::from(rgb(palette(cx).accent));
    let comes = arrive(part(stage.time, 0., 0.35));
    let console = Bounds::new(
        point(
            px((stage.width - POINTS.width * side) / 2.),
            px(stage.height * TABLE - POINTS.height * side + (1. - comes) * stage.of(260.)),
        ),
        size(px(POINTS.width * side), px(POINTS.height * side)),
    );
    let slot = f32::from(console.top()) + SLOT * side;
    // It falls faster and faster until it is stopped, and gives in a little.
    let fall = part(stage.time, 0.2, stage.moment).powi(2);
    let knock = (1. - stage.after(0., 0.22)) * f32::from(stage.time >= stage.moment);
    let seated = slot - (CARTRIDGE.1 - INSIDE) * side;
    let top = seated + knock * side * 1.6 - (1. - fall) * (seated + (CARTRIDGE.1 + 3.) * side);
    let left = (stage.width - CARTRIDGE.0 * side) / 2.;
    let on = stage.after(0.02, 0.2);
    let rises = stage.after(0.35, 0.8);

    let sky = stage.paint(side, move |pen, stage| {
        let whole = Bounds::new(pen.origin, size(px(stage.width), px(stage.height)));
        let (high, low) = (ink(0x070b1a), ink(0x16264f));
        pen.window.paint_quad(fill(
            whole,
            linear_gradient(180., linear_color_stop(high, 0.3), linear_color_stop(low, 1.)),
        ));
        // The stripes leave the console for both sides when it turns on.
        let reach = arrive(stage.after(0., 0.5)) * stage.width / 2. / side;
        let (middle, first) = (stage.width / 2. / side, stage.height * TABLE / side - 21.);
        for (row, color) in STRIPES.into_iter().enumerate() {
            let y = first + row as f32 * 2.6;
            pen.spot(middle - reach, y, reach * 2., 2., ink(color).opacity(0.85));
        }
    });
    let picture = brand::logo(LABEL.2 * side);
    let cartridge = div()
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .h(px(slot))
        .overflow_hidden()
        .child(stage.paint(side, move |pen, _| {
            pen.origin += point(px(left), px(top));
            paint_cartridge(pen);
        }))
        .child(
            picture
                .absolute()
                .left(px(left + (LABEL.0 + 0.9) * side))
                .top(px(top + LABEL.1 * side)),
        )
        .child(
            // The light that comes out of the slot.
            div()
                .absolute()
                .left(px(left + side * 2.))
                .w(px((CARTRIDGE.0 - 4.) * side))
                .top(px(slot))
                .h(px(side))
                .shadow(vec![BoxShadow {
                    color: accent.opacity(0.9 * on),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(side * 11.),
                    spread_radius: px(side * 2.),
                }]),
        );
    let lit = |color: Hsla| ink(0x1a2338).blend(color.opacity(on));
    let lights = Lights { line: lit(accent), key: lit(accent), lamp: lit(ink(0x5affb0)) };
    let machine = stage.paint(side, move |pen, _| paint_console(console, lights, pen.window));
    let logo = stage.of(LOGO) * 0.9;
    let size = 0.35 + 0.65 * pop(rises);
    let brand = stage
        .signed(
            0.235,
            ((rises * 4.).min(1.), part(rises, 0.55, 1.)),
            brand::logo(logo).size(px(logo * size)),
            0.,
        )
        // It leaves the label.
        .mt(px((1. - arrive(rises)) * stage.height * 0.3));
    let flash = (1. - stage.after(0., 0.3)) * f32::from(stage.time >= stage.moment);
    let flash = div().absolute().inset_0().bg(white().opacity(0.22 * flash));
    vec![
        sky,
        cartridge.into_any_element(),
        machine,
        brand.into_any_element(),
        flash.into_any_element(),
    ]
}

fn paint_cartridge(pen: &mut Pen) {
    const OUTLINE: u32 = 0x1a1c2c;
    const BODY: u32 = 0xb9bccb;
    const LIGHT: u32 = 0xe4e6f0;
    const SHADE: u32 = 0x8689a0;
    let (width, height) = CARTRIDGE;
    for (x, y, w, h, color) in [
        (2., 0., width - 4., height, OUTLINE),
        (1., 1., width - 2., height, OUTLINE),
        (0., 2., width, height, OUTLINE),
        (2., 1., width - 4., height, BODY),
        (1., 2., width - 2., height, BODY),
        (2., 1., width - 4., 1., LIGHT),
        (1., 2., 1., height, LIGHT),
        (width - 2., 2., 1., height, SHADE),
        // Where the fingers hold it.
        (6., 3., 32., 1., SHADE),
        (6., 5., 32., 1., SHADE),
        (2., 10., 3., 1., SHADE),
        (2., 12., 3., 1., SHADE),
        (2., 14., 3., 1., SHADE),
        (width - 5., 10., 3., 1., SHADE),
        (width - 5., 12., 3., 1., SHADE),
        (width - 5., 14., 3., 1., SHADE),
        // The label.
        (7., 7., 30., 31., OUTLINE),
        (8., 8., 28., 29., 0x101a3a),
    ] {
        pen.spot(x, y, w, h, ink(color));
    }
    for (row, color) in STRIPES.into_iter().enumerate() {
        pen.spot(8., 28. + row as f32, 28., 1., ink(color));
    }
}
