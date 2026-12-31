//! The conversation with one person, opened from the list of the people.
mod bubble;
mod write;

use super::{members::Circle, menu::Choice, *};
use crate::{
    screens::community::direct::{Piece, TalkChange},
    widgets::member_card,
};
use peligames_desktop::matrix::{ChatMessage, Friend, MatrixPresence, Stage};
use std::path::PathBuf;

/// How many messages are seen at first, and how many more each time that older ones are wanted.
const PAGE: usize = 40;
const LETTERS: usize = 4000;

pub(super) struct Chat {
    /// Who it is with. What was being written to this person waits here.
    pub user: String,
    pub field: Entity<TextInput>,
    pub files: Vec<PathBuf>,
    pub scroll: ScrollbarState,
    shown: usize,
    /// The newest message that was drawn.
    newest: Option<String>,
    /// The picture that takes all of the width.
    grown: Option<String>,
    /// It was just opened, and its field takes the keyboard.
    arriving: bool,
    /// The person has the window in front, and not only open.
    attended: bool,
}

impl Chat {
    pub fn new(field: Entity<TextInput>, cx: &mut App) -> Self {
        field.update(cx, |field, _| {
            field.set_max_len(Some(LETTERS));
            (field.rows, field.most_rows, field.enter_sends) = (1, 6, true);
        });
        Self {
            user: String::new(),
            field,
            files: vec![],
            scroll: ScrollbarState::new(),
            shown: PAGE,
            newest: None,
            grown: None,
            arriving: false,
            attended: false,
        }
    }
}

impl Social {
    /// Opens the panel in the conversation with `user`.
    pub(crate) fn visit(&mut self, user: String, cx: &mut Context<Self>) {
        if !self.is_open() {
            self.turn(true, cx);
        }
        self.leave_post(cx);
        self.open_chat(user, Circle::Friends, cx);
    }

    pub(super) fn open_chat(&mut self, user: String, from: Circle, cx: &mut Context<Self>) {
        let chat = &mut self.chat;
        if chat.user != user {
            // What was written to someone never goes to someone else.
            chat.field.update(cx, |field, cx| field.clear(cx));
            chat.files.clear();
            chat.user = user;
        }
        (chat.shown, chat.newest, chat.grown, chat.arriving) = (PAGE, None, None, true);
        self.show(View::Chat(from), cx);
    }


    /// Whether the person is looking at the conversation with `user`.
    pub(crate) fn looks_at(&self, user: &str) -> bool {
        let here = matches!(self.view, View::Chat(_)) && self.opened.is_none();
        here && self.is_open() && self.chat.attended && self.chat.user == user
    }

    fn ask_talk(&self, change: TalkChange, cx: &mut Context<Self>) {
        cx.emit(Event::Talk(self.chat.user.clone(), change));
    }

    /// Takes the keyboard and goes to the end when something new is there, before it is drawn.
    pub(super) fn follow_chat(
        &mut self,
        s: &Entity<Shell>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.chat.attended = w.is_window_active();
        if !matches!(self.view, View::Chat(_)) {
            return;
        }
        if std::mem::take(&mut self.chat.arriving) {
            w.focus(&self.chat.field.focus_handle(cx));
        }
        let shell = s.read(cx);
        let Some(room) = shell.talk(&self.chat.user) else { return };
        let newest = room.messages.last().map(|message| message.id.clone());
        let unread = room.unread > 0;
        if newest != self.chat.newest {
            self.chat.newest.clone_from(&newest);
            self.chat.scroll.scroll.scroll_to_bottom();
        }
        if let Some(newest) = newest.filter(|_| unread && self.looks_at(&self.chat.user)) {
            self.ask_talk(TalkChange::Read(newest), cx);
        }
    }

    /// Who it is with, how the person is and how to end it.
    pub(super) fn chat_header(
        &self,
        s: &Shell,
        close: Stateful<Div>,
        look: Look,
        needs: &mut Needs,
        cx: &Context<Self>,
    ) -> Div {
        let user = &self.chat.user;
        needs.people.push(user.clone());
        let friends = s.matrix_friends();
        let friend = friends.iter().find(|friend| friend.user == *user);
        let member = members::member(s, &friends, user);
        let card = s.member_card(user);
        let backdrop = member_card::backdrop_of(card);
        let writing = s.talk(user).is_some_and(|room| room.typing.contains(user));
        let state = match member.presence {
            _ if writing => look.text(s, "writing"),
            _ if friend.is_none_or(|friend| friend.stage != Stage::Friends) => user.clone(),
            _ if member.game.is_some() => String::new(),
            MatrixPresence::Offline => look.shared(s, "offline"),
            MatrixPresence::Idle => look.shared(s, "away"),
            MatrixPresence::Dnd => look.shared(s, "busy_person"),
            MatrixPresence::Online => look.shared(s, "online"),
        };
        let state = (!state.is_empty()).then(|| {
            let quiet = members::quiet(card, look);
            look.note(state).truncate().text_color(quiet).into_any_element()
        });
        let end = friend.map(|friend| {
            let leave = FriendChange::Leave { room: friend.room.clone() };
            let choice = Choice::risky(
                "social-end-chat".into(),
                "close",
                "end_chat",
                Event::Friend(user.clone(), leave),
                s.community.friends.waiting_since(user),
            );
            let id = String::from("social-chat-menu");
            let button = look
                .icon_button(id.clone(), "community-menu", look.text(s, "chat_menu"))
                .rounded_full();
            self.menu(s, id, button, vec![choice], look, cx)
        });
        let solid = |button: Div| {
            member_card::solid(backdrop, look.px(8.), cx).flex_shrink_0().child(button)
        };
        members::dressed(look.row(10.), card, px(0.), None)
            .child(solid(div().child(self.back(s, look, cx))))
            .child(members::who(s, member, card, state, look, cx))
            .children(end.map(solid))
            .child(solid(div().child(close)))
    }

    /// All that is under the top of the panel.
    pub(super) fn chat_page(
        &self,
        s: &Shell,
        needs: &mut Needs,
        bar: Option<AnyElement>,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let friend = s.friend(&self.chat.user);
        let page = div().flex_1().min_h_0().flex().flex_col();
        let friend = match friend {
            Some(friend) if friend.stage != Stage::Received => friend,
            other => return page.child(self.chat_door(s, other, look, cx)),
        };
        let room = s.talk(&friend.user);
        let encrypted = room.is_some_and(|room| room.info.encrypted);
        let waiting = (friend.stage == Stage::Asked).then(|| {
            let name = s.community.short_name(&friend.user);
            look.note(look.text(s, "chat_waiting").replace("{name}", &name))
                .debug_selector(|| "social-chat-waiting".into())
                .flex_shrink_0()
                .px(look.px(16.))
                .py(look.px(9.))
                .bg(look.accent.opacity(0.1))
        });
        let messages = div()
            .id("social-chat")
            .debug_selector(|| "social-chat".into())
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.chat.scroll.scroll)
            .p(look.px(PADDING))
            .child(self.messages(s, &friend, needs, look, cx));
        page.map(|d| Self::moves_thumb(d, |s| &mut s.chat.scroll, cx))
            .children(waiting)
            .child(div().relative().flex_1().min_h_0().child(messages).children(bar))
            .child(if encrypted {
                look.note(look.text(s, "chat_encrypted")).flex_shrink_0().p(look.px(16.))
            } else {
                self.chat_writer(s, needs, look, cx)
            })
    }

    /// What is there before the two of them agree to talk.
    fn chat_door(&self, s: &Shell, friend: Option<Friend>, look: Look, cx: &Context<Self>) -> Div {
        let user = &self.chat.user;
        let name = s.community.short_name(user);
        let since = s.community.friends.waiting_since(user);
        let ask = |button: Stateful<Div>, change: FriendChange| {
            let user = user.clone();
            button.children(look.working(since, 10., s.preferences.reduce_motion)).on_click(
                cx.listener(move |_, _, _, cx| {
                    cx.emit(Event::Friend(user.clone(), change.clone()));
                }),
            )
        };
        let (said, buttons) = match friend {
            Some(friend) => {
                let room = friend.room;
                let accept =
                    look.button("social-chat-accept", "check", look.shared(s, "accept"), true);
                let refuse =
                    look.button("social-chat-refuse", "close", look.shared(s, "refuse"), false);
                let buttons = vec![
                    ask(accept, FriendChange::Accept { room: room.clone() }),
                    ask(refuse, FriendChange::Leave { room }),
                ];
                ("chat_asked", buttons)
            }
            None if since.is_some() => {
                let ring = pelican_loading(cx, look.px(64.), s.preferences.reduce_motion);
                let opening = look.note(look.text(s, "chat_opening"));
                return door(look).child(ring).child(opening);
            }
            None => {
                let talk = look.button(
                    "social-chat-begin",
                    "community-comment",
                    look.text(s, "talk"),
                    true,
                );
                ("chat_none", vec![ask(talk, FriendChange::Add)])
            }
        };
        door(look)
            .child(look.avatar(s, user, 72.))
            .child(div().text_center().child(look.text(s, said).replace("{name}", &name)))
            .child(look.row(8.).children(buttons))
    }
}

fn door(look: Look) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(look.px(16.))
        .px(look.px(30.))
}
