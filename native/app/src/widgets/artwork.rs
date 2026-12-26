//! Launcher artwork shipped inside the executable, independent of its installation path.
use gpui::{Image, ImageFormat, Img, img};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

include!(concat!(env!("OUT_DIR"), "/embedded_assets.rs"));

pub fn bytes(name: &str) -> Option<&'static [u8]> {
    ASSETS
        .iter()
        .find_map(|&(key, bytes)| (name == key).then_some(bytes))
}

pub fn embedded_image(name: &str) -> Option<Arc<Image>> {
    let format = match name.rsplit_once('.')?.1 {
        "svg" => ImageFormat::Svg,
        "png" => ImageFormat::Png,
        "jpg" => ImageFormat::Jpeg,
        "webp" => ImageFormat::Webp,
        _ => return None,
    };
    let source = bytes(name)?;
    static IMAGES: OnceLock<Mutex<HashMap<String, Arc<Image>>>> = OnceLock::new();
    let images = IMAGES.get_or_init(|| Mutex::new(HashMap::new()));
    let mut images = images
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    Some(
        images
            .entry(name.to_owned())
            .or_insert_with(|| Arc::new(Image::from_bytes(format, source.to_vec())))
            .clone(),
    )
}

pub fn artwork(name: &str) -> Img {
    img(embedded_image(name).unwrap_or_else(|| Arc::new(Image::empty())))
}
