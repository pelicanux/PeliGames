//! Bounded RAM-only LRU cache for remote HTTPS & data-URI add-on thumbnails (never persisted to disk).
use gpui::{Context, RenderImage};
use image::{GenericImageView, imageops::FilterType};
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};

const MAX_RAM_IMAGES: usize = 96;
const MAX_THUMB_WIDTH: u32 = 400;
const MAX_THUMB_HEIGHT: u32 = 240;

#[derive(Clone)]
enum Entry {
    Loading,
    Ready(Arc<RenderImage>),
    Failed,
}

#[derive(Default)]
pub(super) struct MediaCache {
    entries: HashMap<String, Entry>,
    order: VecDeque<String>,
}

impl MediaCache {
    pub(super) fn get_or_fetch(
        &mut self,
        url: &str,
        host: &peligames_desktop::DesktopServices,
        cx: &mut Context<super::Panel>,
    ) -> Option<Arc<RenderImage>> {
        match self.entries.get(url) {
            Some(Entry::Ready(img)) => {
                let ready = img.clone();
                self.touch(url);
                return Some(ready);
            }
            Some(Entry::Loading | Entry::Failed) => return None,
            None => {}
        }

        self.insert_bounded(url.to_string(), Entry::Loading);
        let key = url.to_string();
        let store_key = key.clone();
        let host = host.clone();
        cx.spawn(async move |this, cx| {
            let decoded = cx
                .background_executor()
                .spawn(async move {
                    let bytes = if let Some(b64) = peligames_addon_kit::native_ui::embedded_image(&key) {
                        decode_base64(b64)?
                    } else {
                        host.addon_media_memory(&key)?
                    };
                    decode_thumbnail(&bytes)
                })
                .await;

            let _ = this.update(cx, |panel, cx| {
                match decoded {
                    Ok(img) => panel.media.insert_bounded(store_key, Entry::Ready(img)),
                    Err(_) => panel.media.insert_bounded(store_key, Entry::Failed),
                }
                cx.notify();
            });
        })
        .detach();
        None
    }

    fn touch(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
            self.order.push_back(key.to_string());
        }
    }

    fn insert_bounded(&mut self, key: String, entry: Entry) {
        if let Some(pos) = self.order.iter().position(|k| k == &key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.clone());
        self.entries.insert(key, entry);
        while self.order.len() > MAX_RAM_IMAGES {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            }
        }
    }
}

fn decode_thumbnail(bytes: &[u8]) -> Result<Arc<RenderImage>, String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let dyn_img = reader.decode().map_err(|e| e.to_string())?;
    let (w, h) = dyn_img.dimensions();
    let resized = if w > MAX_THUMB_WIDTH || h > MAX_THUMB_HEIGHT {
        dyn_img.resize(MAX_THUMB_WIDTH, MAX_THUMB_HEIGHT, FilterType::Triangle)
    } else {
        dyn_img
    };
    let mut rgba = resized.into_rgba8();
    for px in rgba.pixels_mut() {
        px.0.swap(0, 2);
    }
    Ok(Arc::new(RenderImage::new(smallvec::smallvec![
        image::Frame::new(rgba)
    ])))
}

fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = [0u8; 4];
    let mut len = 0usize;
    let mut pad = 0usize;
    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                pad += 1;
                buf[len] = 0;
                len += 1;
                if len == 4 {
                    emit_base64_block(buf, pad, &mut out);
                    len = 0;
                    pad = 0;
                }
                continue;
            }
            _ => return Err("Invalid base64 image data".into()),
        };
        if pad > 0 {
            return Err("Invalid base64 padding".into());
        }
        buf[len] = val;
        len += 1;
        if len == 4 {
            emit_base64_block(buf, 0, &mut out);
            len = 0;
        }
    }
    if len != 0 {
        return Err("Truncated base64 image".into());
    }
    Ok(out)
}

fn emit_base64_block(b: [u8; 4], pad: usize, out: &mut Vec<u8>) {
    out.push((b[0] << 2) | (b[1] >> 4));
    if pad < 2 {
        out.push((b[1] << 4) | (b[2] >> 2));
    }
    if pad == 0 {
        out.push((b[2] << 6) | b[3]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ram_lru_evicts_oldest_past_capacity_and_decodes_base64() {
        let mut cache = MediaCache::default();
        for i in 0..(MAX_RAM_IMAGES + 12) {
            cache.insert_bounded(format!("https://img.example/{i}.jpg"), Entry::Failed);
        }
        assert_eq!(cache.entries.len(), MAX_RAM_IMAGES);
        assert_eq!(cache.order.len(), MAX_RAM_IMAGES);
        assert!(!cache.entries.contains_key("https://img.example/0.jpg"));
        assert!(cache.entries.contains_key("https://img.example/12.jpg"));

        assert_eq!(decode_base64("SGVsbG8=").unwrap(), b"Hello");
    }
}
