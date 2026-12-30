//! An open post: its picture as it was sent and, in the panel, the like and the comments.
use super::{
    super::{
        line::{Choice, Line, choice},
        side::{self, Kind},
    },
    posts::heart,
    *,
};
use crate::{
    screens::community::gallery::{Post, Work},
    widgets::icons::loading_ring,
};

const LIKE: &str = "full-screen-like";
const COMMENT: &str = "full-screen-comment";
const SAID: &str = "full-screen-said-";
const DELETE: &str = "full-screen-post-delete";
const REPORT: &str = "full-screen-post-report";

fn post(s: &Shell, id: &str) -> Option<Post> {
    s.posts().into_iter().find(|post| post.id == id)
}

impl FullScreen {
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
        let about = [post.game.clone(), Some(age(s, post.sent_ms))];
        let about: Vec<_> = about.into_iter().flatten().collect();
        let mut lines = vec![Line::Heading(about.join(" · "))];
        lines.extend(post.caption.clone().map(Line::Text));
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
        lines.extend(comments.into_iter().map(|comment| Line::Said {
            id: format!("{SAID}{}", comment.id).into(),
            who: format!("{} · {}", name_of(s, &comment.sender), age(s, comment.ts)),
            text: comment.body.clone(),
        }));
        lines.push(Line::Heading(String::new()));
        let mine = s.community.session.user_id.as_deref() == Some(&post.author);
        let (id, icon, label, sure, work) = if mine {
            (DELETE, "library-trash", "delete_post", "sure_delete_post", Work::Delete)
        } else {
            (REPORT, "runner-warning", "report_post", "sure_report_post", Work::Report)
        };
        let label =
            if self.community.sure.as_ref().is_some_and(|sure| sure == id) { sure } else { label };
        let line = choice(id, icon, text(label), cx);
        lines.push(Line::Choice(Choice { busy: gallery.working(&work), ..line }));
        Some((name_of(s, &post.author), lines))
    }

    pub(in super::super) fn confirm_post(
        &mut self,
        post: String,
        id: &SharedString,
        cx: &mut Context<Self>,
    ) -> bool {
        let change = match id.as_ref() {
            LIKE => return self.like_chosen_post(cx),
            COMMENT => {
                let text = self.community.comment.clone();
                self.begin_writing(Purpose::Comment, text, cx);
                return true;
            }
            DELETE | REPORT if !self.community.is_sure(id) => return true,
            DELETE => GalleryChange::Delete { post },
            REPORT => GalleryChange::Report { post },
            _ => return false,
        };
        cx.emit(Event::Community(Ask::Change(change)));
        true
    }

    pub(in super::super) fn send_comment(&mut self, cx: &mut Context<Self>) {
        let text = self.community.comment.clone();
        if let Some(post) = self.open_post().filter(|_| !text.is_empty()) {
            let change = GalleryChange::Comment { post, text };
            cx.emit(Event::Community(Ask::Change(change)));
        }
    }

    /// The picture of the open post, beside the panel.
    pub(in super::super) fn post_picture(
        &self,
        s: &Shell,
        id: &str,
        metrics: &Metrics,
        cx: &App,
    ) -> Option<AnyElement> {
        let post = post(s, id)?;
        let content = match s.community.media.picture(&post.picture) {
            Some(picture) => {
                img(picture.clone()).size_full().object_fit(ObjectFit::Contain).into_any_element()
            }
            None => loading_ring(cx, metrics.px(40.), self.reduced),
        };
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
                .into_any_element(),
        )
    }
}
