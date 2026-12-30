//! The cartridge that a member gets, in points that stay sharp in any scale.
use gpui::{prelude::*, *};
use image::imageops::{FilterType, resize};
use peligames_desktop::matrix::chat::Cartridge;
use std::{cell::RefCell, collections::HashMap, sync::Arc};

/// The points of the drawing, with room for the crown and the sparkles around the plastic.
const DRAWING: (f32, f32) = (24., 28.);
/// The points of the plastic alone.
const PLASTIC: (f32, f32) = (20., 23.);
/// Each point is drawn as this many before it is reduced to the size on the screen.
const ENLARGED: u32 = 8;

macro_rules! drawings {
    ($($name:literal),+ $(,)?) => {
        [$(include_bytes!(concat!("../../../assets/members/cartridge-", $name, ".png"))),+]
    };
}

/// In the order of the cartridges.
const DRAWINGS: [&[u8]; Cartridge::COUNT] = drawings![
    "new",
    "1-month",
    "2-months",
    "6-months",
    "1-year",
    "2-years",
    "3-years",
    "4-years",
    "5-years",
    "6-years",
    "7-years",
    "8-years",
    "9-years",
    "10-years",
    "channel-1",
    "channel-2",
    "channel-3",
];

thread_local! {
    static CACHE: RefCell<HashMap<(&'static str, u32), Arc<RenderImage>>> = Default::default();
}

fn read(cartridge: Cartridge, width: u32) -> Result<Arc<RenderImage>, ImageCacheError> {
    let points = image::load_from_memory(DRAWINGS[cartridge.index()])?.into_rgba8();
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

/// The one before a name, with a plastic of the height `tall` and what is seen under the mouse. The
/// crown and the sparkles go past it.
pub fn badge(cartridge: Cartridge, id: SharedString, tall: f32, hint: String) -> Stateful<Div> {
    let side = tall / PLASTIC.1;
    let past = |whole: f32, room: f32| px((room - whole) / 2. * side);
    div()
        .id(id)
        .debug_selector(move || format!("cartridge-{}", cartridge.key()))
        .relative()
        .flex_shrink_0()
        .w(px(PLASTIC.0 * side))
        .h(px(tall))
        .tooltip(super::super::hint::label(hint))
        .child(
            div()
                .absolute()
                .left(past(DRAWING.0, PLASTIC.0))
                // There is one more row over it, for the crown.
                .top(past(DRAWING.1 + 1., PLASTIC.1))
                .child(picture(cartridge, side)),
        )
}
