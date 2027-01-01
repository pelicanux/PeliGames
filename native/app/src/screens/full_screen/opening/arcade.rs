//! A coin falls into an arcade machine, which lights up and asks for the start button.
use super::stage::{Stage, arrive, ink, part, pop, scatter, words};
use gpui::{prelude::*, *};
use std::f32::consts::{PI, TAU};

const GOLD: u32 = 0xffc933;
const GOLD_LIGHT: u32 = 0xfff0a8;
const GOLD_DARK: u32 = 0xb97a12;
/// From one lamp to the next, around the screen.
const LAMPS: f32 = 46.;
const LAMP_COLORS: [u32; 3] = [0xffd24a, 0xff5c8a, 0x4ad7ff];
const STARS: usize = 70;
const COIN: f32 = 84.;
/// The plate with the slot.
const PLATE: (f32, f32) = (190., 230.);

pub fn draw(stage: Stage, credit: String, start: String) -> Vec<AnyElement> {
    let on = stage.after(0.02, 0.25);
    let space = stage.paint(stage.of(1.), move |pen, stage| {
        let whole = Bounds::new(pen.origin, size(px(stage.width), px(stage.height)));
        let (high, low) = (ink(0x12082b), ink(0x2b0f4f));
        pen.window.paint_quad(fill(
            whole,
            linear_gradient(180., linear_color_stop(high, 0.), linear_color_stop(low, 1.)),
        ));
        let (width, height) = (stage.width / stage.scale, stage.height / stage.scale);
        // Stars that come from the middle, as in the games with spaceships.
        for star in 0..STARS {
            let way = scatter(star, 0.618) * TAU;
            let far = (scatter(star, 0.414) + stage.time * 0.55).fract();
            let reach = far * far * width * 0.7;
            let side = 1.5 + far * 4.;
            let (x, y) = (width / 2. + way.cos() * reach, height / 2. + way.sin() * reach);
            pen.spot(x, y, side, side, white().opacity(far * 0.7 * on));
        }
        lamps(pen, stage, (width, height), on);
    });
    // The plate waits for the coin and then leaves.
    let gone = stage.after(0.18, 0.45).powi(2);
    let plate_top = stage.height * 0.5 + gone * stage.height * 0.7;
    let plate = stage.paint(stage.of(1.), move |pen, stage| {
        pen.origin += point(px((stage.width - stage.of(PLATE.0)) / 2.), px(plate_top));
        let lit = stage.after(0., 0.05);
        let area = |x: f32, y: f32, w: f32, h: f32| {
            Bounds::new(
                pen.origin + point(px(stage.of(x)), px(stage.of(y))),
                size(px(stage.of(w)), px(stage.of(h))),
            )
        };
        let boxes = [
            (area(0., 0., PLATE.0, PLATE.1), 18., ink(0x0b0618)),
            (area(4., 4., PLATE.0 - 8., PLATE.1 - 8.), 15., ink(0x3b3550)),
            (area(4., 4., PLATE.0 - 8., 5.), 3., ink(0x6d6690)),
            (area(65., 30., 60., 120.), 10., ink(0x0b0618)),
            (area(69., 34., 52., 112.), 8., ink(0x7a1230).blend(ink(0xff4a6e).opacity(lit))),
            (area(89., 48., 12., 84.), 4., ink(0x0b0618)),
            (area(55., 176., 80., 26.), 6., ink(0x0b0618)),
        ];
        for (bounds, radius, color) in boxes {
            let corners = px(stage.of(radius));
            pen.window.paint_quad(fill(bounds, color).corner_radii(corners));
        }
    });
    let coin = (stage.time < stage.moment).then(|| {
        let fall = part(stage.time, 0.08, stage.moment);
        let bottom = stage.height * 0.5 + stage.of(90.);
        let y = -stage.of(COIN) + fall * fall * (bottom + stage.of(COIN));
        // It turns, and ends on its edge, to enter.
        let turned = ((1. - fall) * PI * 3.5 + PI / 2.).cos().abs().powf(0.6).max(0.12);
        stage.paint(stage.of(1.), move |pen, stage| {
            let (side, wide) = (stage.of(COIN), stage.of(COIN) * turned);
            let middle = pen.origin + point(px(stage.width / 2.), px(y));
            for (inset, color) in
                [(0., GOLD_DARK), (0.06, GOLD), (0.2, GOLD_DARK), (0.25, GOLD_LIGHT)]
            {
                let (w, h) = (wide * (1. - inset * 2.), side * (1. - inset * 2.));
                let area = Bounds::new(middle - point(px(w / 2.), px(h / 2.)), size(px(w), px(h)));
                let round = fill(area, ink(color)).corner_radii(px(w / 2.));
                pen.window.paint_quad(round);
            }
        })
    });
    let flash = (1. - stage.after(0., 0.25)) * f32::from(stage.time >= stage.moment);
    let flash = div().absolute().inset_0().bg(ink(GOLD).opacity(0.3 * flash));
    let comes = stage.after(0.35, 0.85);
    let brand =
        stage.brand(0.42, (comes * 5.).min(1.), 1.).mt(px((pop(comes) - 1.) * stage.height * 0.5));
    let blink = f32::from((stage.time * 2.6).fract() < 0.62) * stage.after(0.85, 0.9);
    let start = words(start, stage.of(56.), ink(GOLD))
        .top(px(stage.height * 0.74))
        .w_full()
        .text_center()
        .opacity(blink);
    let credit = words(credit, stage.of(34.), white())
        .bottom(px(stage.of(52.)))
        .right(px(stage.of(64.)))
        .opacity(arrive(stage.after(0.02, 0.12)));
    let mut layers = vec![space, plate];
    layers.extend(coin);
    layers.extend([
        flash.into_any_element(),
        brand.into_any_element(),
        start.into_any_element(),
        credit.into_any_element(),
    ]);
    layers
}

/// The lamps of the frame, lit one after the other.
fn lamps(
    pen: &mut crate::screens::library::console::Pen,
    stage: &Stage,
    (width, height): (f32, f32),
    on: f32,
) {
    let (inset, side) = (20., 12.);
    let (columns, rows) =
        (((width - inset * 2.) / LAMPS).round(), ((height - inset * 2.) / LAMPS).round());
    let count = (columns + rows) as usize * 2;
    for lamp in 0..count {
        let at = lamp as f32;
        let (x, y) = if at < columns {
            (at / columns, 0.)
        } else if at < columns + rows {
            (1., (at - columns) / rows)
        } else if at < columns * 2. + rows {
            (1. - (at - columns - rows) / columns, 1.)
        } else {
            (0., 1. - (at - columns * 2. - rows) / rows)
        };
        let lit = (lamp + (stage.time * 9.) as usize).is_multiple_of(3);
        let color = ink(LAMP_COLORS[lamp % 3]);
        let color = ink(0x2a1d45).blend(color.opacity(on * if lit { 1. } else { 0.3 }));
        let middle = point(
            px(stage.of(inset + x * (width - inset * 2.))),
            px(stage.of(inset + y * (height - inset * 2.))),
        );
        let round = |side: f32| {
            let side = px(stage.of(side));
            Bounds::new(pen.origin + middle - point(side / 2., side / 2.), size(side, side))
        };
        if lit {
            let glow = fill(round(side * 2.2), color.opacity(0.22 * on));
            pen.window.paint_quad(glow.corner_radii(px(stage.of(side * 1.1))));
        }
        pen.window.paint_quad(fill(round(side), color).corner_radii(px(stage.of(side / 2.))));
    }
}
