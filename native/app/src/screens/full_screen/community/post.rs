//! An open post: what it shows, as it was sent, and, in the panel, the like and the comments.
use super::{
    super::{
        line::{Choice, Line, choice},
        side::{self, Kind},
    },
    posts::heart,
    *,
};
use crate::screens::community::gallery::{Post, Work};

const PLAY: &str = "full-screen-play";
const TURN: &str = "full-screen-post-turn";
const LIKE: &str = "full-screen-like";
const COMMENT: &str = "full-screen-comment";
const SAID: &str = "full-screen-said-";
const EDIT: &str = "full-screen-comment-edit";
const ERASE: &str = "full-screen-comment-delete";
const DELETE: &str = "full-screen-post-delete";
const REPORT: &str = "full-screen-post-report";

fn post(s: &Shell, id: &str) -> Option<Post> {
    s.posts().into_iter().find(|post| post.id == id)
}

impl FullScreen {
    /// Leaves the focus of the panel in the field of the comment.
    pub(in super::super) fn focus_comment(&mut self) {
        if let Some(side) = &mut self.side {
            side.nav.focus(COMMENT);
        }
    }

    pub(super) fn open_post(&self) -> Option<String> {
        match self.side.as_ref().map(|side| &side.kind) {
            Some(Kind::Post(id)) => Some(id.clone()),
            _ => None,
        }
    }

    pub(in super::super) fn like_chosen_post(&mut self, cx: &mut Context<Self>) -> bool {
        let post = self.chosen_post();
        let known = post.is_some();
        if let Some(post) = post {
            cx.emit(Event::Community(Ask::Like(post)));
        }
        known
    }

    pub(in super::super) fn post_lines(
        &self,
        s: &Shell,
        id: &str,
        metrics: &Metrics,
        cx: &App,
    ) -> Option<(String, Vec<Line>)> {
        let post = post(s, id)?;
        let text = |key: &str| self.text(key, cx);
        let about = [post.game.clone(), Some(s.time_since(post.sent_ms))];
        let about: Vec<_> = about.into_iter().flatten().collect();
        let mut lines = vec![Line::Heading(about.join(" · "))];
        let video = post.cover().is_some_and(|media| media.kind == MediaKind::Video);
        if video {
            let watch = choice(PLAY, "library-play", text("watch_video"), cx);
            lines.push(Line::Choice(match s.playing(id) {
                Some(playing) => Choice {
                    label: playing.text(&s.preferences.language),
                    note: text("cancel"),
                    line: playing.line(),
                    ..watch
                },
                None => watch,
            }));
        }
        if let Some(count) = post.count(self.community.turned) {
            let turn = choice(TURN, "hub-right", text("next_picture"), cx);
            lines.push(Line::Choice(Choice { note: count, ..turn }));
        }
        // Without anything else, the text is in the place of the picture.
        lines.extend(post.text.clone().filter(|_| post.cover().is_some()).map(Line::Text));
        let (icon, ink) = heart(&post, cx);
        lines.push(Line::Choice(Choice {
            icon: icon_colored(icon, ink).size(metrics.px(20.)).into_any_element(),
            note: post.likes.to_string(),
            ..choice(LIKE, icon, text(if post.liked { "liked" } else { "like" }), cx)
        }));
        let gallery = &s.community.gallery;
        lines.push(Line::Field {
            id: COMMENT.into(),
            purpose: Purpose::Comment,
            text: self.community.comment.clone(),
            busy: gallery.working(&Work::Comment),
        });
        let comments = s.comments(id);
        if !comments.is_empty() {
            lines.push(Line::Heading(format!("{} · {}", text("comments"), comments.len())));
        }
        let sure = |id: &str| self.community.sure.as_ref().is_some_and(|sure| sure == id);
        for comment in comments {
            let id = SharedString::from(format!("{SAID}{}", comment.id));
            if let Some(edit) = self.community.edit.as_ref().filter(|e| e.comment == comment.id) {
                lines.push(Line::Field {
                    id: EDIT.into(),
                    purpose: Purpose::Edit,
                    text: edit.text.clone(),
                    busy: gallery.working(&Work::Comment),
                });
                continue;
            }
            let edited = comment.edited.then(|| text("edited"));
            let when: Vec<_> = Some(s.time_since(comment.ts)).into_iter().chain(edited).collect();
            lines.push(Line::Said {
                id,
                who: s.community.short_name(&comment.sender),
                card: s.member_card(&comment.sender),
                when: when.join(" · "),
                text: comment.body.clone(),
            });
            if self.community.picked.as_ref() == Some(&comment.id) {
                let label = if sure(ERASE) { "sure_delete_comment" } else { "delete_comment" };
                lines.push(Line::Choice(choice(EDIT, "library-edit", text("edit_comment"), cx)));
                lines.push(Line::Choice(Choice {
                    busy: gallery.working(&Work::Delete),
                    ..choice(ERASE, "library-trash", text(label), cx)
                }));
            }
        }
        lines.push(Line::Heading(String::new()));
        let mine = s.community.session.user_id.as_deref() == Some(&post.author);
        let (id, icon, label, asked, work) = if mine {
            (DELETE, "library-trash", "delete_post", "sure_delete_post", Work::Delete)
        } else {
            (REPORT, "runner-warning", "report_post", "sure_report_post", Work::Report)
        };
        let label = if sure(id) { asked } else { label };
        let line = choice(id, icon, text(label), cx);
        lines.push(Line::Choice(Choice { busy: gallery.working(&work), ..line }));
        Some((s.community.short_name(&post.author), lines))
    }

    pub(in super::super) fn confirm_post(
        &mut self,
        post: String,
        id: &SharedString,
        cx: &mut Context<Self>,
    ) -> bool {
        let change = match id.as_ref() {
            PLAY => {
                cx.emit(Event::Community(Ask::Play(post)));
                return true;
            }
            TURN => {
                let shell = self.shell.upgrade();
                let post = shell.and_then(|shell| self::post(shell.read(cx), &post));
                if let Some(post) = post.filter(|post| !post.media.is_empty()) {
                    // After the last one comes the first.
                    let here = post.place(self.community.turned);
                    self.community.turned = (here + 1) % post.media.len();
                    cx.notify();
                }
                return true;
            }
            LIKE => return self.like_chosen_post(cx),
            COMMENT => {
                let text = self.community.comment.clone();
                self.begin_writing(Purpose::Comment, text, cx);
                return true;
            }
            EDIT => {
                self.edit_comment(cx);
                return true;
            }
            DELETE | REPORT | ERASE if !self.community.is_sure(id) => return true,
            ERASE => match self.community.picked.take() {
                Some(post) => GalleryChange::Delete { post },
                None => return false,
            },
            DELETE => GalleryChange::Delete { post },
            REPORT => GalleryChange::Report { post },
            id => return self.pick_comment(id, cx),
        };
        cx.emit(Event::Community(Ask::Change(change)));
        true
    }

    /// Opens or closes the choices of a comment of the person.
    fn pick_comment(&mut self, id: &str, cx: &App) -> bool {
        let Some((id, shell)) = id.strip_prefix(SAID).zip(self.shell.upgrade()) else {
            return false;
        };
        let post = self.open_post().unwrap_or_default();
        let s = shell.read(cx);
        let me = s.community.session.user_id.as_deref();
        let mine = s.comments(&post).iter().any(|c| c.id == id && Some(c.sender.as_str()) == me);
        if mine {
            let open = self.community.picked.as_deref() == Some(id);
            self.community.picked = (!open).then(|| id.to_owned());
            self.community.sure = None;
        }
        mine
    }

    fn edit_comment(&mut self, cx: &mut Context<Self>) {
        let post = self.open_post().unwrap_or_default();
        let picked = self.community.picked.take();
        if let Some((comment, shell)) = picked.zip(self.shell.upgrade()) {
            let comments = shell.read(cx).comments(&post);
            let body = comments.iter().find(|c| c.id == comment).map(|c| c.body.clone());
            self.community.edit = body.map(|text| Edit { comment, text });
        }
        if let Some(edit) = &self.community.edit {
            let text = edit.text.clone();
            self.begin_writing(Purpose::Edit, text, cx);
        }
    }

    pub(in super::super) fn send_edit(&mut self, cx: &mut Context<Self>) {
        if let Some(Edit { comment, text }) = self.community.edit.as_ref()
            && !text.is_empty()
        {
            let change = GalleryChange::Edit { comment: comment.clone(), text: text.clone() };
            cx.emit(Event::Community(Ask::Change(change)));
        }
    }

    pub(in super::super) fn send_comment(&mut self, cx: &mut Context<Self>) {
        let text = self.community.comment.clone();
        if let Some(post) = self.open_post().filter(|_| !text.is_empty()) {
            let change = GalleryChange::Comment { post, text };
            cx.emit(Event::Community(Ask::Change(change)));
        }
    }

    pub(super) fn open_post_needs(&self, s: &Shell, needs: &mut Needs) {
        let post = self.open_post().and_then(|id| post(s, &id));
        let Some(post) = post else {
            return;
        };
        let Some(media) = post.media.get(post.place(self.community.turned)) else {
            return;
        };
        needs.pictures.extend(post.media.iter().filter_map(PostMedia::picture).cloned());
        let picture = media.picture().cloned();
        if media.kind == MediaKind::Video {
            needs.pictures.extend(picture);
        } else {
            needs.whole.extend(picture);
        }
    }

    /// What the open post shows, beside the panel.
    pub(in super::super) fn post_stage(
        &self,
        s: &Shell,
        id: &str,
        metrics: &Metrics,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let post = post(s, id)?;
        let content = match (post.media.get(post.place(self.community.turned)), &post.text) {
            (Some(media), _) => s.post_picture(media, ObjectFit::Contain, metrics.px(64.), cx),
            (None, Some(text)) => div()
                .id("full-screen-post-words")
                .max_w(metrics.px(900.))
                .max_h_full()
                .overflow_y_scroll()
                .p(metrics.px(40.))
                .rounded(metrics.px(RADIUS))
                .bg(rgb(palette(cx).surface))
                .text_size(metrics.px(28.))
                .line_height(metrics.px(42.))
                .child(text.clone())
                .into_any_element(),
            (None, None) => return None,
        };
        let play = s.play_button(&post, "full-screen", metrics.px(96.), cx).map(|button| {
            let button = button.on_click(cx.listener(move |_, _, _, cx| {
                cx.stop_propagation();
                cx.emit(Event::Community(Ask::Play(post.id.clone())));
            }));
            div().absolute().inset_0().flex().items_center().justify_center().child(button)
        });
        Some(
            div()
                .debug_selector(|| "full-screen-post-picture".into())
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .right(metrics.px(side::WIDTH))
                .p(metrics.px(MARGIN))
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x000000d8))
                .child(content)
                .children(play)
                .into_any_element(),
        )
    }
}
