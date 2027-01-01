//! A cartridge with an empty label over the stripes.
use super::{Pen, STRIPES, ink};

/// The whole of it, in points, and how much goes into the console.
pub const SIZE: (f32, f32) = (44., 46.);
pub const INSIDE: f32 = 12.;
/// The middle of the free part of the label.
pub const LABEL: (f32, f32) = (22., 18.);

#[derive(Clone, Copy)]
pub struct Plastic {
    pub body: u32,
    pub light: u32,
    pub shade: u32,
}

pub const GREY: Plastic = Plastic { body: 0xb9bccb, light: 0xe4e6f0, shade: 0x8689a0 };

pub fn paint(pen: &mut Pen, plastic: Plastic) {
    const OUTLINE: u32 = 0x1a1c2c;
    let (width, height) = SIZE;
    let Plastic { body, light, shade } = plastic;
    for (x, y, w, h, color) in [
        (2., 0., width - 4., height, OUTLINE),
        (1., 1., width - 2., height, OUTLINE),
        (0., 2., width, height, OUTLINE),
        (2., 1., width - 4., height, body),
        (1., 2., width - 2., height, body),
        (2., 1., width - 4., 1., light),
        (1., 2., 1., height, light),
        (width - 2., 2., 1., height, shade),
        // Where the fingers hold it.
        (6., 3., 32., 1., shade),
        (6., 5., 32., 1., shade),
        (2., 10., 3., 1., shade),
        (2., 12., 3., 1., shade),
        (2., 14., 3., 1., shade),
        (width - 5., 10., 3., 1., shade),
        (width - 5., 12., 3., 1., shade),
        (width - 5., 14., 3., 1., shade),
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
