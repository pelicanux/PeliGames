//! The picture, the GIF or the video of a post, drawn in the same way by the window and by the
//! full screen, and the videos on their way to the player of the computer.
use crate::{
    screens::community::{gallery::Post, moving::Moving},
    state::Shell,
    widgets::{
        icons::icon_colored,
        pelican_loading::pelican_loading,
        palette,
        progress_outline::progress_outline,
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::matrix::chat::MediaKind;

#[derive(Clone, Debug, PartialEq)]
pub struct PostMedia {
    pub kind: MediaKind,
    pub url: String,
    /// What is seen of a video before it plays.
    pub preview: Option<String>,
}

impl PostMedia {
    /// The picture that stands for it.
    pub fn picture(&self) -> Option<&String> {
        match self.kind {
            MediaKind::Video => self.preview.as_ref(),
            _ => Some(&self.url),
        }
    }
}

/// A video that is coming to be seen.
pub struct Playing {
    post: String,
    moving: Moving,
    _task: Task<()>,
}

impl Shell {
    /// What a post shows, in all of the frame that it is put in. `side` is the size of what is
    /// there while there is no picture.
    pub fn post_picture(
        &self,
        media: &PostMedia,
        fit: ObjectFit,
        side: Pixels,
        cx: &App,
    ) -> AnyElement {
        let still = self.preferences.reduce_motion;
        let picture = media.picture().and_then(|url| self.community.media.picture(url));
        match picture {
            Some(picture) => {
                let drawn = img(picture.clone()).size_full().object_fit(fit);
                if picture.frame_count() > 1 && !still {
                    // It only moves when it is known from one frame to the next.
                    let id = SharedString::from(format!("post-gif-{}", media.url));
                    drawn.id(id).into_any_element()
                } else {
                    drawn.into_any_element()
                }
            }
            None if media.picture().is_none() => {
                let muted = Hsla::from(rgb(palette(cx).muted));
                icon_colored("community-video", muted.opacity(0.4)).size(side).into_any_element()
            }
            None => pelican_loading(cx, side * 1.3, still),
        }
    }

    /// The button over a video, in the middle of its picture. While the video comes, it says how
    /// much is here and cancels.
    pub fn play_button(
        &self,
        post: &Post,
        prefix: &str,
        side: Pixels,
        cx: &App,
    ) -> Option<Stateful<Div>> {
        post.cover().filter(|media| media.kind == MediaKind::Video)?;
        let accent = rgb(palette(cx).accent);
        let id = SharedString::from(format!("{prefix}-play-{}", post.id));
        let (selector, group) = (id.to_string(), id.clone());
        let button = div()
            .id(id)
            .debug_selector(move || selector)
            .group(group.clone())
            .relative()
            .size(side)
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(black().opacity(0.62))
            .cursor_pointer()
            .hover(|d| d.bg(black().opacity(0.82)))
            .text_color(white())
            .text_size(side * 0.22)
            .font_weight(FontWeight::BOLD);
        let Some(moving) = self.playing(&post.id) else {
            // The drawing leans to the left.
            let play = icon_colored("library-play", white()).size(side * 0.46).ml(side * 0.05);
            return Some(button.border_2().border_color(white().opacity(0.85)).child(play));
        };
        let said = moving.percent().map(|percent| format!("{percent}%")).unwrap_or_default();
        let line = moving
            .line()
            .map(|line| progress_outline(line, side / 2., accent, self.preferences.reduce_motion));
        Some(
            button
                .children(line)
                .child(div().group_hover(group.clone(), |d| d.invisible()).child(said))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .invisible()
                        .group_hover(group, |d| d.visible())
                        .child(icon_colored("close", white()).size(side * 0.36)),
                ),
        )
    }

    /// The video of `post`, while it comes.
    pub fn playing(&self, post: &str) -> Option<&Moving> {
        self.community.gallery.playing.as_ref().filter(|p| p.post == post).map(|p| &p.moving)
    }

    pub fn play_video(&mut self, post: &str, cx: &mut Context<Self>) {
        if let Some(post) = self.posts().into_iter().find(|found| found.id == post) {
            self.play(post, cx);
        }
    }

    /// Brings the video of a post and opens it in the player of the computer. Asked again, it
    /// cancels.
    pub fn play(&mut self, post: Post, cx: &mut Context<Self>) {
        cx.notify();
        if self.community.gallery.playing.take().is_some_and(|playing| playing.post == post.id) {
            return;
        }
        let Some(media) = post.cover().cloned().filter(|media| media.kind == MediaKind::Video)
        else {
            return;
        };
        let phase = self.i18n.section("full-screen", "opening_video");
        let moving = Moving::begin(
            phase,
            |community| community.gallery.playing.as_mut().map(|playing| &mut playing.moving),
            cx,
        );
        let transfer = moving.transfer();
        let name = format!("video-{}-{}", self.community.short_name(&post.author), post.sent_ms);
        let host = self.services.clone();
        let task = cx.spawn(async move |this, cx| {
            if cfg!(test) {
                return std::future::pending().await;
            }
            let brought = {
                let host = host.clone();
                let bringing = async move { host.matrix_video(&media.url, &name, &transfer) };
                cx.background_executor().spawn(bringing).await
            };
            let opened = this.update(cx, |shell, cx| {
                cx.notify();
                // The player may be the one to end this wait, so it is not of the button.
                let opening = cx.spawn(async move |this, cx| {
                    let result = match brought {
                        Ok(path) => host.open_local_file(&path.to_string_lossy()).await,
                        Err(error) => Err(error),
                    };
                    if let Err(error) = result {
                        let _ = this.update(cx, |shell, cx| shell.video_failed(error, cx));
                    }
                });
                opening.detach();
                shell.community.gallery.playing = None;
            });
            let _ = opened;
        });
        self.community.gallery.playing = Some(Playing { post: post.id, moving, _task: task });
    }

    fn video_failed(&mut self, error: String, cx: &mut Context<Self>) {
        let title = self.i18n.section("full-screen", "video");
        self.push_notice("error", Some(&title), error, None, cx);
    }
}
