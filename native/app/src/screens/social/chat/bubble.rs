//! The messages of a conversation: the ones of the person at one side and the others at the other.
use super::*;
use crate::{
    screens::community::{
        direct::{file_name, media_of},
        media::extract_urls,
    },
    widgets::transfer,
};
use peligames_desktop::matrix::chat::MediaKind;

/// Messages of someone within this time are together, with the hour only under the last one.
const TOGETHER: i64 = 5 * 60_000;
const PICTURE: f32 = 250.;
/// The room of the button of a message, beside the widest one.
const MENU: f32 = 38.;
/// How many GIFs move at the same time.
const MOVING: usize = 4;

/// Whether `text` is only some emojis, which are drawn larger.
fn only_emojis(text: &str) -> bool {
    let text = text.trim();
    let emoji = |letter: char| match letter as u32 {
        // What joins and changes them, the hearts and the symbols, and then the emojis themselves.
        0x200d | 0xfe0f | 0x2190..=0x2bff | 0x1f000..=0x1faff => true,
        _ => false,
    };
    !text.is_empty() && text.chars().count() <= 8 && text.chars().all(emoji)
}

impl Social {
    pub(super) fn messages(
        &self,
        s: &Shell,
        friend: &Friend,
        needs: &mut Needs,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let list = div().flex().flex_col();
        let room = s.talk(&friend.user);
        let all = room.map(|room| room.messages.as_slice()).unwrap_or_default();
        let first = all.len().saturating_sub(self.chat.shown);
        let shown = &all[first..];
        let media = shown.iter().rev().filter_map(media_of);
        let mut gifs = 0;
        for media in media {
            let moves = media.kind == MediaKind::Gif && gifs < MOVING;
            gifs += usize::from(moves);
            let grown = self.chat.grown.as_ref() == Some(&media.url);
            let wanted = if moves || grown { &mut needs.whole } else { &mut needs.pictures };
            wanted.extend(media.picture().cloned());
        }
        let older = (first > 0 || room.is_some_and(|room| room.prev_batch.is_some())).then(|| {
            let button =
                look.button("social-chat-older", "community", look.text(s, "chat_older"), false);
            let still = s.preferences.reduce_motion;
            let ring = room
                .is_some_and(|room| room.loading_older)
                .then(|| loading_ring(cx, look.px(18.), still));
            let button = ring.is_none().then(|| {
                button.on_click(cx.listener(|s, _, _, cx| {
                    s.chat.shown += PAGE;
                    s.ask_talk(TalkChange::Older, cx);
                    cx.notify();
                }))
            });
            div().flex().justify_center().pb(look.px(14.)).children(button).children(ring)
        });
        let nothing = shown.is_empty().then(|| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(look.px(8.))
                .py(look.px(30.))
                .text_center()
                .child(look.text(s, "chat_empty"))
                .child(look.note(look.text(s, "chat_private")))
        });
        let lines = shown.iter().enumerate().map(|(index, message)| {
            let next = shown.get(index + 1);
            let last = next.is_none_or(|next| {
                next.sender != message.sender || next.ts - message.ts > TOGETHER
            });
            self.told(s, message, last, look, cx)
        });
        list.children(older).children(nothing).children(lines)
    }

    /// `last` is whether what comes next is of someone else or of another moment.
    fn told(
        &self,
        s: &Shell,
        message: &ChatMessage,
        last: bool,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let mine = s.community.session.user_id.as_ref() == Some(&message.sender);
        let media = media_of(message);
        let file = message.url.is_some() && media.is_none();
        let text = message.caption().filter(|_| !file);
        let large = media.is_none() && text.is_some_and(only_emojis);
        let bare = large || (media.is_some() && text.is_none());
        let words = text.map(|text| {
            let words = div()
                .debug_selector(|| "social-words".into())
                .px(look.px(12.))
                .py(look.px(7.))
                .child(text.to_owned());
            if large { words.text_size(look.px(32.)).line_height(look.px(42.)) } else { words }
        });
        let links = extract_urls(text.unwrap_or_default()).into_iter().take(4).enumerate();
        let links = links.map(|(index, url)| {
            let url = url.to_owned();
            let open = url.clone();
            look.row(6.)
                .id(SharedString::from(format!("social-link-{}-{index}", message.id)))
                .px(look.px(12.))
                .pb(look.px(7.))
                .cursor_pointer()
                .text_color(look.accent)
                .hover(|d| d.underline())
                .child(div().min_w_0().truncate().child(url))
                .on_click(move |_, _, cx| cx.open_url(&open))
        });
        let selector = format!("social-said-{}", message.id);
        let bubble = div()
            .debug_selector(move || selector)
            .min_w_0()
            .flex()
            .flex_col()
            .rounded(look.px(14.))
            .overflow_hidden()
            .when(!bare, |d| {
                d.bg(if mine { look.accent.opacity(0.24) } else { look.muted.opacity(0.16) })
            })
            .children(media.map(|media| self.chat_picture(s, message, media, look, cx)))
            .children(file.then(|| self.chat_file(s, message, mine, look, cx)))
            .children(words)
            .children(links);
        let line = Self::has_menu(look.row(4.), menu::said_menu_id(&message.id), cx)
            .group(menu::comment_group(&message.id))
            // Not over the bubble, whose height would be the one of wider lines.
            .w(look.px(look.wide * 0.82 + MENU))
            .map(|d| if mine { d.flex_row_reverse().ml_auto() } else { d })
            .child(bubble)
            .child(self.message_menu(s, message, mine, look, cx));
        let edited = message.edited.then(|| look.shared(s, "edited"));
        let when: Vec<_> = Some(s.time_since(message.ts)).into_iter().chain(edited).collect();
        div().flex().flex_col().pb(look.px(if last { 12. } else { 3. })).child(line).when(
            last,
            |d| {
                let when = look.note(when.join(" · ")).px(look.px(6.)).pt(look.px(2.));
                d.child(div().flex().when(mine, |d| d.justify_end()).child(when))
            },
        )
    }

    fn message_menu(
        &self,
        s: &Shell,
        message: &ChatMessage,
        mine: bool,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let of = message.id.clone();
        let talk = |change| Event::Talk(self.chat.user.clone(), change);
        let mut choices = vec![];
        if let Some(text) = message.caption() {
            choices.push(Choice::copy(format!("social-copy-{of}"), "copy", text.to_owned()));
        }
        if message.url.is_some() {
            let keep = talk(TalkChange::Keep(of.clone()));
            choices.push(Choice::ask(
                format!("social-keep-{of}"),
                "hub-download",
                "save_file",
                keep,
            ));
        }
        if mine {
            choices.push(Choice::risky(
                format!("social-erase-{of}"),
                "library-trash",
                "delete",
                talk(TalkChange::Erase(of.clone())),
                s.community.direct.erasing_since(&of),
            ));
        }
        self.hidden_menu(s, &of, "message_menu", choices, look, cx)
    }

    /// A picture in its own shape, which a click makes as wide as the conversation.
    fn chat_picture(
        &self,
        s: &Shell,
        message: &ChatMessage,
        media: PostMedia,
        look: Look,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let known = media.picture().and_then(|url| s.community.media.picture(url));
        let shape = known.map_or(9. / 16., |picture| {
            let size = picture.size(0);
            size.height.0 as f32 / size.width.0.max(1) as f32
        });
        let video = media.kind == MediaKind::Video;
        let grown = self.chat.grown.as_ref() == Some(&media.url) && !video;
        let most = if grown { look.wide * 0.82 } else { PICTURE };
        // A tall one is not higher than what is seen at once.
        let wide = most.min(if grown { 560. } else { 300. } / shape);
        let id = format!("social-chat-picture-{}", message.id);
        let selector = id.clone();
        let play =
            s.play_button(&Post::of(message), "social-chat", look.px(52.), cx).map(|button| {
                let play = message.id.clone();
                let button = button.on_click(cx.listener(move |s, _, _, cx| {
                    cx.stop_propagation();
                    s.ask_talk(TalkChange::Play(play.clone()), cx);
                }));
                div().absolute().inset_0().flex().items_center().justify_center().child(button)
            });
        let picture = s.post_picture(&media, ObjectFit::Cover, look.px(34.), cx);
        div()
            .id(SharedString::from(id))
            .debug_selector(move || selector)
            .relative()
            .flex_shrink_0()
            .w(look.px(wide))
            .h(look.px(wide * shape))
            .flex()
            .items_center()
            .justify_center()
            .rounded(look.px(14.))
            .clip_corners()
            .bg(palette(cx).card2)
            .when(!video, |d| {
                d.cursor_pointer().on_click(cx.listener(move |s, _, _, cx| {
                    s.chat.grown = (!grown).then(|| media.url.clone());
                    cx.notify();
                }))
            })
            .child(picture)
            .children(play)
    }

    /// A file by its name and, when it is of someone else, the button that saves it and then shows
    /// where it is.
    fn chat_file(
        &self,
        s: &Shell,
        message: &ChatMessage,
        mine: bool,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let direct = &s.community.direct;
        let saving = direct.keeping(&message.id).is_some();
        let language = &s.preferences.language;
        let size = message.size.map(|size| transfer::size(size, language.starts_with("pt")));
        let id = message.id.clone();
        let keep = cx.listener(move |s, _, _, cx| {
            s.ask_talk(TalkChange::Keep(id.clone()), cx);
        });
        let button = match (direct.keeping(&message.id), direct.kept(&message.id)) {
            (Some(moving), _) => look
                .moving_button(
                    "social-cancel-keep",
                    moving,
                    look.text(s, "cancel"),
                    language,
                    s.preferences.reduce_motion,
                )
                .on_click(keep),
            (None, Some(path)) => {
                let folder = path.parent().unwrap_or(path).to_owned();
                look.button("social-kept", "check", look.text(s, "open_folder"), false).on_click(
                    cx.listener(move |_, _, _, cx| cx.emit(Event::Folder(folder.clone()))),
                )
            }
            (None, None) => {
                let id = format!("social-save-{}", message.id);
                look.button(id, "hub-download", look.text(s, "save_file"), true).on_click(keep)
            }
        };
        div()
            .flex()
            .flex_col()
            .gap(look.px(9.))
            .p(look.px(12.))
            .child(
                look.row(10.)
                    .child(icon_colored("menu-document", look.accent).size(look.px(26.)))
                    .child(
                        div()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(file_name(message)),
                            )
                            .children(size.map(|size| look.note(size))),
                    ),
            )
            .children((!mine || saving).then(|| div().flex().child(button)))
    }
}

#[cfg(test)]
mod tests {
    use super::only_emojis;

    #[test]
    fn a_message_of_emojis_is_told_from_a_text() {
        assert!(only_emojis("😀") && only_emojis(" ❤️🎮 "));
        assert!(!only_emojis("") && !only_emojis("ok 😀") && !only_emojis("10"));
        assert!(!only_emojis(&"😀".repeat(9)));
    }
}
