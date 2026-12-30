//! What the smooth backgrounds of the themes share.

pub type Color = [f32; 3];

/// A pixel of the image covers this much of the window.
const PIXEL: f32 = 1.5;
const LARGEST: f32 = 1440.;

/// Image size for a window.
pub fn size_for(width: f32, height: f32) -> (u32, u32) {
    let (width, height) = (width.max(1.), height.max(1.));
    let scale = (1. / PIXEL).min(LARGEST / width.max(height));
    let side = |length: f32| (length * scale).ceil().max(1.) as u32;
    (side(width), side(height))
}

pub fn mix(from: Color, to: Color, amount: f32) -> Color {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * amount)
}

pub fn color(value: u32) -> Color {
    let [_, red, green, blue] = value.to_be_bytes();
    [red, green, blue].map(f32::from)
}

/// An opaque pixel, in BGRA.
pub fn pixel(color: Color) -> [u8; 4] {
    let [red, green, blue] = color.map(|value| value.clamp(0., 255.) as u8);
    [blue, green, red, 255]
}
