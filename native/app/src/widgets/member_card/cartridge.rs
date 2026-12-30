//! The cartridge that the time as a member gives, in points that stay sharp in any scale.
use gpui::{prelude::*, *};
use image::imageops::{FilterType, resize};
use peligames_desktop::matrix::chat::Cartridge;
use std::{cell::RefCell, collections::HashMap, sync::Arc};

/// The points of the drawing, with room for the crown and the sparkles around the plastic.
const DRAWING: (f32, f32) = (24., 28.);
/// The room it takes beside a name: the plastic, and as tall as the seal.
const BESIDE: (f32, f32) = (20., 18.);
/// Each point is drawn as this many before it is reduced to the size on the screen.
const ENLARGED: u32 = 8;

macro_rules! drawing {
    ($name:literal) => {
        include_bytes!(concat!("../../../assets/members/cartridge-", $name, ".png"))
    };
}

fn drawing(cartridge: Cartridge) -> &'static [u8] {
    match cartridge {
        Cartridge::Gray => drawing!("gray"),
        Cartridge::Blue => drawing!("blue"),
        Cartridge::Red => drawing!("red"),
        Cartridge::Silver => drawing!("silver"),
        Cartridge::Gold => drawing!("gold"),
        Cartridge::Holographic => drawing!("holographic"),
    }
}

thread_local! {
    static CACHE: RefCell<HashMap<(&'static str, u32), Arc<RenderImage>>> = Default::default();
}

fn read(cartridge: Cartridge, width: u32) -> Result<Arc<RenderImage>, ImageCacheError> {
    let points = image::load_from_memory(drawing(cartridge))?.into_rgba8();
    let (columns, rows) = points.dimensions();
    let height = (width * rows).div_ceil(columns);
    let large = resize(&points, columns * ENLARGED, rows * ENLARGED, FilterType::Nearest);
    let mut pixels = resize(&large, width, height, FilterType::Triangle);
    // GPUI reads them as BGRA.
    pixels.chunks_exact_mut(4).for_each(|pixel| pixel.swap(0, 2));
    Ok(Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(pixels)])))
}

/// The whole drawing, with points of `side`.
pub fn picture(cartridge: Cartridge, side: f32) -> Img {
    img(move |window: &mut Window, _: &mut App| {
        let width = (DRAWING.0 * side * window.scale_factor()).round().max(1.) as u32;
        let key = (cartridge.key(), width);
        if let Some(known) = CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
            return Some(Ok(known));
        }
        let picture = read(cartridge, width);
        if let Ok(picture) = &picture {
            CACHE.with(|cache| cache.borrow_mut().insert(key, picture.clone()));
        }
        Some(picture)
    })
    .w(px(DRAWING.0 * side))
    .h(px(DRAWING.1 * side))
    .flex_shrink_0()
}

/// The one beside a name, which does not make the line taller.
pub fn beside_name(cartridge: Cartridge, scale: f32) -> Div {
    let past = |whole: f32, room: f32| px(((room - whole) / 2. * scale).round());
    div()
        .debug_selector(move || format!("cartridge-{}", cartridge.key()))
        .relative()
        .flex_shrink_0()
        .w(px(BESIDE.0 * scale))
        .h(px(BESIDE.1 * scale))
        .child(
            div()
                .absolute()
                .left(past(DRAWING.0, BESIDE.0))
                .top(past(DRAWING.1, BESIDE.1))
                .child(picture(cartridge, scale)),
        )
}
