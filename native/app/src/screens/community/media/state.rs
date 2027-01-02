//! Media domain state, image/GIF decoding caches, and bounded async fetch tasks.
use crate::{state::Shell, widgets::picture_cache::PictureCache};
use gpui::*;
use image::AnimationDecoder;
use peligames_desktop::matrix::{GifMedia, chat::AvatarNews};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    sync::Arc,
};

pub struct MediaState {
    pub avatars: HashMap<String, Option<Arc<RenderImage>>>,
    pub avatar_loading: HashSet<String>,
    pub avatar_version: u64,
    /// By the address of each one: small, whole or of an external GIF.
    media_images: PictureCache<String>,
    pub media_loading: HashSet<String>,
    pub gifs: HashMap<String, Option<GifMedia>>,
    pub gif_loading: HashSet<String>,
    /// The ones that went away to make room, which only come back when they are drawn.
    let_go: HashSet<String>,
    missed: RefCell<HashSet<String>>,
    pub tasks: HashMap<String, Task<()>>,
}

impl MediaState {
    pub fn new() -> Self {
        Self {
            avatars: HashMap::new(),
            avatar_loading: HashSet::new(),
            avatar_version: 0,
            media_images: PictureCache::default(),
            media_loading: HashSet::new(),
            gifs: HashMap::new(),
            gif_loading: HashSet::new(),
            let_go: HashSet::new(),
            missed: RefCell::default(),
            tasks: HashMap::new(),
        }
    }

    pub fn invalidate_user_avatar(&mut self, user: &str) {
        self.avatars.remove(user);
        self.avatar_loading.remove(user);
        self.tasks.remove(&format!("avatar:{user}"));
        self.avatar_version += 1;
    }

    pub fn reset(&mut self, retired: &mut Vec<Arc<RenderImage>>) {
        let before = std::mem::replace(self, Self::new());
        retired.extend(before.avatars.into_values().flatten());
        let mut pictures = before.media_images;
        retired.extend(pictures.take(|_| true));
        self.avatar_version = before.avatar_version;
    }

    /// Makes room for the pictures in `limit` bytes.
    pub fn trim(&mut self, limit: usize) -> Vec<Arc<RenderImage>> {
        let gone = self.media_images.trim(limit).into_iter();
        // They stay as asked for, not to be brought again by who only looks for what is new.
        gone.map(|(key, picture)| {
            self.let_go.insert(key);
            picture
        })
        .collect()
    }

    pub fn let_go_any(&self) -> bool {
        !self.let_go.is_empty()
    }

    /// The picture of an address, which is asked again when it had gone away.
    pub fn image(&self, key: &str) -> Option<&Arc<RenderImage>> {
        let key = key.to_owned();
        let known = self.media_images.get(&key);
        if known.is_none() && self.let_go.contains(&key) {
            self.missed.borrow_mut().insert(key);
        }
        known
    }
}

pub fn decode_render_image(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        if let Ok(decoder) = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes)) {
            let mut frames: smallvec::SmallVec<[image::Frame; 1]> = smallvec::SmallVec::new();
            for frame_res in decoder.into_frames().take(120) {
                if let Ok(frame) = frame_res {
                    let delay = frame.delay();
                    let mut buf = smaller(frame.into_buffer(), FRAME_POINTS);
                    for pixel in buf.pixels_mut() {
                        pixel.0.swap(0, 2);
                    }
                    frames.push(image::Frame::from_parts(buf, 0, 0, delay));
                }
            }
            if !frames.is_empty() {
                fit_together(&mut frames);
                return Some(Arc::new(RenderImage::new(frames)));
            }
        }
    }
    let decoded = image::load_from_memory(bytes).ok()?;
    let mut rgba = decoded.into_rgba8();
    for pixel in rgba.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(smallvec::smallvec![
        image::Frame::new(rgba)
    ])))
}

/// The most points of one frame of a GIF, and of all of them together: they all stay in memory.
const FRAME_POINTS: f32 = 640. * 420.;
const GIF_POINTS: f32 = 12. * 1024. * 1024.;

fn smaller(frame: image::RgbaImage, points: f32) -> image::RgbaImage {
    let (width, height) = frame.dimensions();
    let ratio = (points / (width as f32 * height as f32)).sqrt();
    if ratio >= 1. {
        return frame;
    }
    let side = |side: u32| ((side as f32 * ratio) as u32).max(1);
    image::imageops::thumbnail(&frame, side(width), side(height))
}

/// Makes the frames of a long GIF smaller, all of them alike.
fn fit_together(frames: &mut [image::Frame]) {
    let each = GIF_POINTS / frames.len() as f32;
    for frame in frames {
        let delay = frame.delay();
        let buffer = std::mem::take(frame.buffer_mut());
        *frame = image::Frame::from_parts(smaller(buffer, each), 0, 0, delay);
    }
}

pub fn user_of_identity(identity: &str) -> &str {
    match identity.match_indices(':').nth(1) {
        Some((idx, _)) => &identity[..idx],
        None => identity,
    }
}

pub fn extract_urls(text: &str) -> Vec<&str> {
    text.split_whitespace()
        .filter_map(|tok| {
            let s = tok.trim_end_matches(|c: char| {
                matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']')
            });
            if s.starts_with("https://") || s.starts_with("http://") {
                Some(s)
            } else {
                None
            }
        })
        .collect()
}

pub fn is_gif_url(url: &str) -> bool {
    let lower = url.to_lowercase();
    lower.contains("tenor.com/")
        || lower.contains("giphy.com/")
        || lower.contains("klipy.")
        || lower.ends_with(".gif")
}

pub fn extract_gif_links(text: &str) -> Vec<String> {
    extract_urls(text)
        .into_iter()
        .filter(|u| is_gif_url(u))
        .take(3)
        .map(str::to_string)
        .collect()
}

const WHOLE: &str = "whole:";

/// The name of a picture in the cache when it is the one that was sent, and not a small copy.
pub fn whole_picture(mxc: &str) -> String {
    format!("{WHOLE}{mxc}")
}

impl MediaState {
    /// A posted picture, as good as it is now.
    pub fn picture(&self, mxc: &str) -> Option<&Arc<RenderImage>> {
        self.image(&whole_picture(mxc)).or_else(|| self.image(mxc))
    }
}

impl MediaState {
    /// A picture that is already here.
    #[cfg(test)]
    pub fn arrived(&mut self, mxc: &str, picture: Arc<RenderImage>) {
        self.media_images.insert(mxc.to_owned(), picture);
    }

    /// Lets go of the pictures as they were sent, which are big, except the `wanted` ones.
    pub fn keep_whole(&mut self, wanted: &[String], retired: &mut Vec<Arc<RenderImage>>) {
        let kept: Vec<_> = wanted.iter().map(|mxc| whole_picture(mxc)).collect();
        let goes = |key: &String| key.starts_with(WHOLE) && !kept.contains(key);
        self.media_loading.retain(|key| !goes(key));
        self.tasks.retain(|key, _| {
            !key.strip_prefix("media:")
                .is_some_and(|key| goes(&key.into()))
        });
        self.let_go.retain(|key| !goes(key));
        retired.extend(self.media_images.take(goes));
    }
}

impl Shell {
    pub fn ensure_matrix_avatars_and_media(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        let mut needed_avatars = Vec::new();
        if let Some(me) = &self.community.session.user_id {
            if !self.community.media.avatars.contains_key(me)
                && self.community.media.avatar_loading.insert(me.clone())
            {
                needed_avatars.push(me.clone());
            }
        }
        let room_snap = self.community.channels.current_room().map(|room| {
            let members: Vec<String> = room.members.iter().take(40).cloned().collect();
            let msgs: Vec<(String, String, Option<String>, Option<String>, String)> = room
                .messages
                .iter()
                .rev()
                .take(40)
                .map(|m| {
                    (
                        m.sender.clone(),
                        m.msgtype.clone(),
                        m.url.clone(),
                        m.mimetype.clone(),
                        m.body.clone(),
                    )
                })
                .collect();
            (members, msgs)
        });
        if let Some((members, msgs)) = room_snap {
            for u in members {
                if !self.community.media.avatars.contains_key(&u)
                    && self.community.media.avatar_loading.insert(u.clone())
                {
                    needed_avatars.push(u);
                }
            }
            for (sender, msgtype, url, mimetype, body) in msgs {
                if !self.community.media.avatars.contains_key(&sender)
                    && self.community.media.avatar_loading.insert(sender.clone())
                {
                    needed_avatars.push(sender);
                }
                if msgtype == "m.image"
                    && let Some(mxc) = url
                {
                    let animated = matches!(mimetype.as_deref(), Some("image/gif" | "image/webp"));
                    self.fetch_matrix_picture(mxc, animated, cx);
                }
                for link in extract_gif_links(&body) {
                    if !self.community.media.gifs.contains_key(&link)
                        && self.community.media.gif_loading.insert(link.clone())
                    {
                        let host = self.services.clone();
                        let link_bg = link.clone();
                        let task_key = format!("gif:{link}");
                        let key_done = task_key.clone();
                        let task = cx.spawn(async move |this, cx| {
                            let media = cx
                                .background_executor()
                                .spawn(async move {
                                    let resolved = host.matrix_gif_media(&link_bg).ok()??;
                                    Some((link_bg, resolved))
                                })
                                .await;
                            let _ = this.update(cx, |s, cx| {
                                s.community.media.tasks.remove(&key_done);
                                if let Some((orig, gif)) = media {
                                    s.community.media.gifs.insert(orig, Some(gif.clone()));
                                    if !gif.video
                                        && s.community.media.media_loading.insert(gif.src.clone())
                                    {
                                        s.fetch_external_gif_image(gif.src, cx);
                                    }
                                    cx.notify();
                                }
                            });
                        });
                        self.community.media.tasks.insert(task_key, task);
                    }
                }
            }
        }
        for user in needed_avatars {
            self.fetch_matrix_avatar(user, cx);
        }
    }

    /// Asks for a posted picture once: small, or `whole` as it was sent.
    pub fn fetch_matrix_picture(&mut self, mxc: String, whole: bool, cx: &mut Context<Self>) {
        let media = &mut self.community.media;
        let key = if whole {
            whole_picture(&mxc)
        } else {
            mxc.clone()
        };
        if cfg!(test)
            || media.media_images.contains(&key)
            || !media.media_loading.insert(key.clone())
        {
            return;
        }
        let host = self.services.clone();
        let task_key = format!("media:{key}");
        let key_done = task_key.clone();
        let task = cx.spawn(async move |this, cx| {
            let rendered = cx
                .background_executor()
                .spawn(async move {
                    let thumb = if whole { None } else { Some((800, 600)) };
                    let fetched = host
                        .matrix_fetch_media(&mxc, thumb, 8 * 1024 * 1024)
                        .ok()??;
                    decode_render_image(&fetched.1).map(|img| (key, img))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.media.tasks.remove(&key_done);
                if let Some((key, img)) = rendered {
                    s.community.media.media_images.insert(key, img);
                    cx.notify();
                }
            });
        });
        self.community.media.tasks.insert(task_key, task);
    }

    /// Asks again for the pictures that had gone away and that the last drawing missed.
    pub(crate) fn bring_back_pictures(&mut self, cx: &mut Context<Self>) {
        for key in self.community.media.missed.take() {
            let media = &mut self.community.media;
            media.let_go.remove(&key);
            media.media_loading.remove(&key);
            if let Some(mxc) = key.strip_prefix(WHOLE) {
                self.fetch_matrix_picture(mxc.into(), true, cx);
            } else if key.starts_with("mxc:") {
                self.fetch_matrix_picture(key, false, cx);
            } else if media.media_loading.insert(key.clone()) {
                self.fetch_external_gif_image(key, cx);
            }
        }
    }

    /// Asks once for the picture of each one of `users`.
    pub fn fetch_matrix_avatars(&mut self, users: Vec<String>, cx: &mut Context<Self>) {
        for user in users {
            let media = &mut self.community.media;
            if !cfg!(test)
                && !media.avatars.contains_key(&user)
                && media.avatar_loading.insert(user.clone())
            {
                self.fetch_matrix_avatar(user, cx);
            }
        }
    }

    /// Shows the picture of `user` that is kept here, and then the one of the server when it is
    /// another.
    fn fetch_matrix_avatar(&mut self, user: String, cx: &mut Context<Self>) {
        let host = self.services.clone();
        let task_key = format!("avatar:{user}");
        let key_done = task_key.clone();
        let task = cx.spawn(async move |this, cx| {
            let kept = cx.background_executor().spawn({
                let (host, user) = (host.clone(), user.clone());
                async move { decode_render_image(&host.matrix_kept_avatar(&user)?) }
            });
            if let Some(picture) = kept.await {
                let _ = this.update(cx, |s, cx| s.show_avatar(&user, Some(picture), cx));
            }
            let news = cx.background_executor().spawn({
                let user = user.clone();
                async move {
                    Ok::<_, String>(match host.matrix_refresh_avatar(&user)? {
                        AvatarNews::Same => None,
                        AvatarNews::Gone => Some(None),
                        AvatarNews::New(bytes) => Some(decode_render_image(&bytes)),
                    })
                }
            });
            let news = news.await;
            let _ = this.update(cx, |s, cx| {
                s.community.media.tasks.remove(&key_done);
                match news {
                    Ok(Some(picture)) => s.show_avatar(&user, picture, cx),
                    Ok(None) => {}
                    // Asked again the next time that it is needed.
                    Err(_) => drop(s.community.media.avatar_loading.remove(&user)),
                }
            });
        });
        self.community.media.tasks.insert(task_key, task);
    }

    fn show_avatar(
        &mut self,
        user: &str,
        picture: Option<Arc<RenderImage>>,
        cx: &mut Context<Self>,
    ) {
        let before = match picture {
            Some(picture) => self.community.media.avatars.insert(user.to_owned(), Some(picture)),
            None => self.community.media.avatars.remove(user),
        };
        self.retired_images.extend(before.flatten());
        cx.notify();
    }

    fn fetch_external_gif_image(&mut self, url: String, cx: &mut Context<Self>) {
        let host = self.services.clone();
        let task_key = format!("gifimg:{url}");
        let key_done = task_key.clone();
        let task = cx.spawn(async move |this, cx| {
            let decoded = cx
                .background_executor()
                .spawn(async move {
                    let bytes = host.matrix_fetch_external_bytes(&url).ok()?;
                    decode_render_image(&bytes).map(|img| (url, img))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.media.tasks.remove(&key_done);
                if let Some((u, img)) = decoded {
                    s.community.media.media_images.insert(u, img);
                    cx.notify();
                }
            });
        });
        self.community.media.tasks.insert(task_key, task);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture() -> Arc<RenderImage> {
        let frame = image::Frame::new(image::RgbaImage::new(10, 10));
        Arc::new(RenderImage::new(smallvec::smallvec![frame]))
    }

    #[core::prelude::v1::test]
    fn a_picture_that_went_away_is_missed_only_when_it_is_drawn() {
        let mut media = MediaState::new();
        for key in ["mxc://a", "whole:mxc://a", "mxc://b"] {
            media.media_images.insert(key.into(), picture());
        }
        assert!(media.trim(0).is_empty() && !media.let_go_any());
        assert_eq!(media.trim(0).len(), 3);
        assert!(media.let_go_any() && media.missed.borrow().is_empty());
        assert!(media.picture("mxc://a").is_none() && media.picture("mxc://c").is_none());
        let missed = ["whole:mxc://a", "mxc://a"].map(String::from);
        assert_eq!(media.missed.take(), HashSet::from(missed));
        // Who closed the picture does not want it whole again.
        media.keep_whole(&[], &mut vec![]);
        assert!(!media.let_go.contains("whole:mxc://a") && media.let_go.contains("mxc://a"));
    }

    #[core::prelude::v1::test]
    fn the_frames_of_a_long_gif_fit_together() {
        let frame = || image::Frame::new(image::RgbaImage::new(640, 420));
        let mut short: Vec<_> = (0..4).map(|_| frame()).collect();
        fit_together(&mut short);
        assert_eq!(short[0].buffer().dimensions(), (640, 420));
        let mut long: Vec<_> = (0..120).map(|_| frame()).collect();
        fit_together(&mut long);
        let points: u32 = long.iter().map(|f| f.buffer().width() * f.buffer().height()).sum();
        assert!(points as f32 <= GIF_POINTS && points as f32 > GIF_POINTS * 0.9);
    }
}
