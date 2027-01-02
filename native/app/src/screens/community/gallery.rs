//! What the community posts, with its likes and comments. They are the messages of one of its
//! rooms: a like is a reaction and a comment is a reply.
use super::{
    album::files_of,
    channels::CommunityRoom,
    media::{
        decode_render_image,
        post::{Playing, PostMedia},
    },
    moving::Moving,
};
use crate::{screens::library::model, state::Shell};
use gpui::*;
use peligames_desktop::achievements::Deed;
use peligames_desktop::matrix::{
    ChannelKind, ChatMessage, ROOM,
    attachment::preview,
    chat::now_ms,
    gallery::{Screenshot, screenshots},
};
use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

const LIKE: &str = "❤️";

#[derive(Default)]
pub struct GalleryState {
    /// The pictures and videos of this computer, once they were looked for.
    pub screenshots: Option<Vec<Screenshot>>,
    looking: Option<Task<()>>,
    /// Small copies of them, or `None` for a file that has none.
    thumbnails: HashMap<PathBuf, Option<Arc<RenderImage>>>,
    /// The ones that are still to be read, one at a time.
    waiting: Vec<PathBuf>,
    reading: Option<Task<()>>,
    /// How many posts the screen has room for.
    wish: usize,
    work: Option<(Work, Instant, Task<()>)>,
    /// The post that is on its way.
    pub posting: Option<Moving>,
    pub(super) playing: Option<Playing>,
    /// Likes given or taken back that the server has not said yet.
    likes: HashMap<String, bool>,
}

/// What is being asked of the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Work {
    Open,
    Post,
    Comment,
    Delete,
    Report,
}

/// What happens to a post, asked for by the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GalleryChange {
    /// Creates the room of the posts, for who runs the community.
    Create,
    Join,
    /// With a text, some files, or both.
    Post {
        text: String,
        files: Vec<PathBuf>,
        game: Option<String>,
    },
    Comment {
        post: String,
        text: String,
    },
    /// Writes a comment of the person again.
    Edit {
        comment: String,
        text: String,
    },
    Delete {
        post: String,
    },
    Report {
        post: String,
    },
}

impl GalleryChange {
    fn work(&self) -> Work {
        match self {
            Self::Create | Self::Join => Work::Open,
            Self::Post { .. } => Work::Post,
            Self::Comment { .. } | Self::Edit { .. } => Work::Comment,
            Self::Delete { .. } => Work::Delete,
            Self::Report { .. } => Work::Report,
        }
    }
}

/// What a screen shows of the community and may not be in memory yet.
#[derive(Clone, Default, PartialEq)]
pub struct Needs {
    pub people: Vec<String>,
    pub pictures: Vec<String>,
    /// The pictures that are wanted as they were sent: the one of the open post, and the GIFs.
    pub whole: Vec<String>,
    pub files: Vec<PathBuf>,
    pub posts: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Post {
    pub id: String,
    pub author: String,
    pub sent_ms: i64,
    pub text: Option<String>,
    /// One video or some pictures.
    pub media: Vec<PostMedia>,
    pub game: Option<String>,
    pub likes: usize,
    pub liked: bool,
    pub comments: usize,
}

impl Post {
    /// What `message` has by itself, without what others did about it.
    pub fn of(message: &ChatMessage) -> Self {
        Self {
            id: message.id.clone(),
            author: message.sender.clone(),
            sent_ms: message.ts,
            text: message.caption().map(str::to_owned),
            media: files_of(message),
            game: message.game.clone(),
            likes: 0,
            liked: false,
            comments: 0,
        }
    }
}

/// How the room of the posts is for this account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gallery {
    Disconnected,
    Loading,
    /// The community has none, and this account may create it.
    Missing {
        can_create: bool,
    },
    Outside,
    Open,
}

impl GalleryState {
    /// Whether the room is being created or entered.
    pub fn opening(&self) -> bool {
        self.working(&Work::Open).is_some()
    }

    pub fn thumbnail(&self, path: &Path) -> Option<Arc<RenderImage>> {
        self.thumbnails.get(path).cloned().flatten()
    }

    /// Asks again for what failed before.
    pub fn forget_wish(&mut self) {
        self.wish = 0;
    }

    /// Whether a small copy of `path` was already tried and there is none.
    pub fn has_no_thumbnail(&self, path: &Path) -> bool {
        self.thumbnails.get(path).is_some_and(Option::is_none)
    }

    /// Gives up on the post that is on its way.
    pub fn cancel_post(&mut self) {
        if self.working(&Work::Post).is_some() {
            self.work = None;
            self.posting = None;
        }
    }

    pub fn working(&self, work: &Work) -> Option<Instant> {
        self.work.as_ref().filter(|(current, ..)| current == work).map(|(_, since, _)| *since)
    }
}

fn hearts(message: &ChatMessage) -> impl Iterator<Item = &(String, String)> {
    message.reactions.iter().filter(|(key, _)| key.starts_with('❤')).flat_map(|(_, by)| by)
}

fn is_post(message: &ChatMessage) -> bool {
    let text = message.msgtype == "m.text" && message.caption().is_some();
    message.reply_to.is_none() && (text || message.media().is_some())
}

impl Shell {
    fn gallery_id(&self) -> Option<&String> {
        let channels = &self.community.channels;
        channels.room_list.iter().find(|room| room.is_gallery()).map(|room| &room.room_id)
    }

    fn gallery_room(&self) -> Option<&CommunityRoom> {
        self.community.channels.rooms.get(self.gallery_id()?)
    }

    pub fn gallery(&self) -> Gallery {
        let channels = &self.community.channels;
        if self.community.session.user_id.is_none() {
            return Gallery::Disconnected;
        }
        match self.gallery_id() {
            Some(_) if self.gallery_room().is_some_and(|room| room.info.joined) => Gallery::Open,
            Some(_) => Gallery::Outside,
            None if !self.community.session.ready || channels.refreshing_rooms => Gallery::Loading,
            None => Gallery::Missing { can_create: self.community.can_create_channels() },
        }
    }

    /// The posts, the newest first.
    pub fn posts(&self) -> Vec<Post> {
        let Some(room) = self.gallery_room() else {
            return vec![];
        };
        let session = &self.community.session;
        let me = session.user_id.as_deref().unwrap_or_default();
        let shown = |message: &&ChatMessage| !session.ignored.contains(&message.sender);
        let mut comments: HashMap<&str, usize> = HashMap::new();
        for post in room.messages.iter().filter(shown).filter_map(|m| m.reply_to.as_deref()) {
            *comments.entry(post).or_default() += 1;
        }
        let post = |message: &ChatMessage| {
            let mut fans: BTreeSet<_> = hearts(message).map(|(user, _)| user.as_str()).collect();
            match self.community.gallery.likes.get(&message.id) {
                Some(true) => drop(fans.insert(me)),
                Some(false) => drop(fans.remove(me)),
                None => {}
            }
            Post {
                likes: fans.len(),
                liked: fans.contains(me),
                comments: comments.get(message.id.as_str()).copied().unwrap_or_default(),
                ..Post::of(message)
            }
        };
        let mut posts: Vec<_> =
            room.messages.iter().filter(shown).filter(|m| is_post(m)).map(post).collect();
        posts.sort_by_key(|post| std::cmp::Reverse(post.sent_ms));
        posts
    }

    /// The comments of a post, the oldest first.
    pub fn comments(&self, post: &str) -> Vec<&ChatMessage> {
        let ignored = &self.community.session.ignored;
        let messages = self.gallery_room().into_iter().flat_map(|room| &room.messages);
        messages
            .filter(|m| m.reply_to.as_deref() == Some(post) && !ignored.contains(&m.sender))
            .collect()
    }

    /// Looks for what a screen of the community needs.
    pub fn bring_community(&mut self, needs: Needs, cx: &mut Context<Self>) {
        self.fetch_member_cards(&needs.people, cx);
        self.fetch_matrix_avatars(needs.people, cx);
        for picture in needs.pictures {
            self.fetch_matrix_picture(picture, false, cx);
        }
        self.community.media.keep_whole(&needs.whole, &mut self.retired_images);
        for picture in needs.whole {
            self.fetch_matrix_picture(picture, true, cx);
        }
        // The ones that are about to go to a room are seen there too.
        let files = needs.files.into_iter().chain(self.community.chat.files.iter().cloned());
        self.show_thumbnails(files.collect(), cx);
        self.wish_posts(needs.posts, cx);
    }

    /// The names of the games that a post may be of: the one of its `picture`, when it is known,
    /// the ones that were played last and then all the others, by name.
    pub fn games_of_post(&self, picture: Option<&Path>) -> Vec<String> {
        let shots = self.community.gallery.screenshots.iter().flatten();
        let app = shots.filter(|shot| Some(shot.path.as_path()) == picture).find_map(|s| s.steam_app.as_ref());
        let own = app.and_then(|app| {
            self.games.iter().find(|game| game.info.app_id.as_ref() == Some(app))
        });
        let all: Vec<_> = (0..self.games.len()).collect();
        let recent = model::recent_from_filtered(&self.games, &all);
        let recent = recent.into_iter().map(|index| &self.games[index]);
        let mut others: Vec<_> = self.games.iter().collect();
        others.sort_by_key(|game| game.info.name.to_lowercase());
        let mut names = vec![];
        for game in own.into_iter().chain(recent).chain(others) {
            if !names.contains(&game.info.name) {
                names.push(game.info.name.clone());
            }
        }
        names
    }

    /// How long ago something was sent, in few letters.
    pub fn time_since(&self, sent_ms: i64) -> String {
        let minutes = (now_ms() - sent_ms).max(0) / 60_000;
        let (key, count) = match minutes {
            0 => ("just_now", 0),
            1..60 => ("minutes_ago", minutes),
            60..1440 => ("hours_ago", minutes / 60),
            _ => ("days_ago", minutes / 1440),
        };
        self.i18n.section("full-screen", key).replace("{n}", &count.to_string())
    }

    /// Asks for older posts until there are `count`.
    pub fn wish_posts(&mut self, count: usize, cx: &mut Context<Self>) {
        if count > self.community.gallery.wish {
            self.community.gallery.wish = count;
            self.fill_gallery(cx);
        }
    }

    /// Asks for one more page of the history while there are fewer posts than wished.
    pub fn fill_gallery(&mut self, cx: &mut Context<Self>) {
        if !cfg!(test)
            && self.gallery() == Gallery::Open
            && self.posts().len() < self.community.gallery.wish
            && let Some(room) = self.gallery_id().cloned()
        {
            self.load_older_matrix_messages(room, cx);
        }
    }

    pub fn look_for_screenshots(&mut self, cx: &mut Context<Self>) {
        let home = self.library_sources.home.clone();
        self.community.gallery.looking = Some(cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { screenshots(&home) }).await;
            let _ = this.update(cx, |shell, cx| {
                shell.community.gallery.looking = None;
                shell.community.gallery.screenshots = Some(found);
                cx.notify();
            });
        }));
    }

    /// Reads small copies of `files`, the ones on the screen, and forgets them all when there are
    /// none.
    pub fn show_thumbnails(&mut self, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        let gallery = &mut self.community.gallery;
        if files.is_empty() {
            gallery.reading = None;
            let pictures = std::mem::take(&mut gallery.thumbnails).into_values().flatten();
            self.retired_images.extend(pictures);
        }
        gallery.waiting = files;
        self.read_thumbnail(cx);
    }

    /// Reads small copies of these `files` too.
    pub fn add_thumbnails(&mut self, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.community.gallery.waiting.extend(files);
        self.read_thumbnail(cx);
    }

    fn read_thumbnail(&mut self, cx: &mut Context<Self>) {
        let gallery = &mut self.community.gallery;
        if gallery.reading.is_some() {
            return;
        }
        gallery.waiting.retain(|path| !gallery.thumbnails.contains_key(path));
        if gallery.waiting.is_empty() {
            return;
        }
        let path = gallery.waiting.remove(0);
        gallery.reading = Some(cx.spawn(async move |this, cx| {
            let (path, picture) = cx
                .background_executor()
                .spawn(async move {
                    let bytes = preview(&path).ok();
                    (path, bytes.and_then(|bytes| decode_render_image(&bytes)))
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                let gallery = &mut shell.community.gallery;
                gallery.reading = None;
                gallery.thumbnails.insert(path, picture);
                shell.read_thumbnail(cx);
                cx.notify();
            });
        }));
    }

    pub fn toggle_like(&mut self, post: String, cx: &mut Context<Self>) {
        let Some(room) = self.gallery_id().cloned() else {
            return;
        };
        // The last one is still on its way.
        if self.community.gallery.likes.contains_key(&post) {
            return;
        }
        let me = self.community.session.user_id.clone().unwrap_or_default();
        let messages = self.gallery_room().map(|room| room.messages.as_slice()).unwrap_or_default();
        let Some(message) = messages.iter().find(|message| message.id == post) else {
            return;
        };
        let given: Vec<_> = hearts(message)
            .filter(|(user, _)| *user == me)
            .map(|(_, event)| event.clone())
            .collect();
        self.community.gallery.likes.insert(post.clone(), given.is_empty());
        cx.notify();
        if cfg!(test) {
            return;
        }
        let host = self.services.clone();
        cx.spawn(async move |this, cx| {
            let (target, liked) = (post.clone(), given.is_empty());
            let result = cx
                .background_executor()
                .spawn(async move {
                    if given.is_empty() {
                        return host.matrix_react(&room, &target, LIKE).map(drop);
                    }
                    given.iter().try_for_each(|event| host.matrix_redact_event(&room, event, None))
                })
                .await;
            let _ = this.update(cx, |shell, cx| match result {
                Ok(()) if liked => shell.achieve_with(Deed::Like, &post, cx),
                Ok(()) => {}
                Err(error) => {
                    shell.community.gallery.likes.remove(&post);
                    shell.gallery_failed(error, cx);
                }
            });
        })
        .detach();
    }

    /// Forgets the likes that the last sync already brought.
    pub fn settle_gallery(&mut self) {
        let me = self.community.session.user_id.clone().unwrap_or_default();
        let mut likes = std::mem::take(&mut self.community.gallery.likes);
        if let Some(room) = self.gallery_room() {
            likes.retain(|post, liked| {
                let message = room.messages.iter().find(|message| message.id == *post);
                message.is_some_and(|m| hearts(m).any(|(user, _)| *user == me) != *liked)
            });
        }
        self.community.gallery.likes = likes;
    }

    /// Says what was done when the screen does not show it by itself.
    pub fn tell_gallery_change(&mut self, change: &GalleryChange, cx: &mut Context<Self>) {
        let said = match change {
            GalleryChange::Post { .. } => "posted",
            GalleryChange::Delete { .. } => "post_deleted",
            GalleryChange::Report { .. } => "post_reported",
            _ => return,
        };
        let message = self.i18n.section("full-screen", said);
        self.push_notice("info", None, message, None, cx);
    }

    fn gallery_failed(&mut self, error: String, cx: &mut Context<Self>) {
        let title = self.i18n.section("full-screen", "posts");
        self.push_notice("error", Some(&title), error, None, cx);
    }

    /// Asks the server for `change` and calls `done` when it was accepted.
    pub fn change_gallery(
        &mut self,
        change: GalleryChange,
        done: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.community.gallery.work.is_some() {
            return;
        }
        if cfg!(test) {
            done(self, cx);
            return;
        }
        let work = change.work();
        let deed = match change {
            GalleryChange::Post { .. } => Some(Deed::Post),
            GalleryChange::Comment { .. } => Some(Deed::Comment),
            _ => None,
        };
        let inside =
            |id: &str| self.community.channels.rooms.get(id).is_some_and(|r| r.info.joined);
        let (room, in_community) = (self.gallery_id().cloned(), inside(ROOM));
        let name = self.i18n.section("full-screen", "gallery_name");
        let host = self.services.clone();
        self.community.gallery.posting = (work == Work::Post).then(|| {
            let phase = self.i18n.section("full-screen", "publishing");
            Moving::begin(phase, |community| community.gallery.posting.as_mut(), cx)
        });
        let posting = self.community.gallery.posting.as_ref().map(Moving::transfer);
        let task = cx.spawn(async move |this, cx| {
            let opened = matches!(change, GalleryChange::Create | GalleryChange::Join);
            let result = cx
                .background_executor()
                .spawn(async move {
                    if change == GalleryChange::Create {
                        return host.matrix_create_channel(&name, ChannelKind::Gallery).map(drop);
                    }
                    let room = room.ok_or("A sala de posts não está mais na comunidade.")?;
                    match change {
                        GalleryChange::Create => Ok(()),
                        GalleryChange::Join => {
                            if !in_community {
                                host.matrix_join_room(ROOM)?;
                            }
                            host.matrix_join_room(&room)
                        }
                        GalleryChange::Post { text, files, game } => {
                            let transfer = posting.unwrap_or_default();
                            host.matrix_post(
                                &room,
                                &text,
                                &files,
                                game.as_deref(),
                                transfer,
                            )
                            .map(drop)
                        }
                        GalleryChange::Comment { post, text } => host
                            .matrix_send_message(&room, &text, Some(post), false, false)
                            .map(drop),
                        GalleryChange::Edit { comment, text } => {
                            host.matrix_edit_message(&room, &comment, &text, false).map(drop)
                        }
                        GalleryChange::Delete { post } => {
                            host.matrix_redact_event(&room, &post, None)
                        }
                        GalleryChange::Report { post } => {
                            host.matrix_report_event(&room, &post, "Post impróprio na comunidade")
                        }
                    }
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.community.gallery.work = None;
                shell.community.gallery.posting = None;
                match result {
                    Ok(()) => {
                        if let Some(deed) = deed {
                            shell.achieve(deed, cx);
                        }
                        done(shell, cx);
                    }
                    Err(error) => shell.gallery_failed(error, cx),
                }
                if opened {
                    shell.refresh_matrix_rooms(cx);
                }
                cx.notify();
            });
        });
        self.community.gallery.work = Some((work, Instant::now(), task));
        cx.notify();
    }
}
