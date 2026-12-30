//! The people of the community and the ones to talk with, each in its tab, and which of them the panel shows
//! over the posts.
use super::{
    members::{Circle, members},
    *,
};
use crate::{screens::community::friends::FriendChange, widgets::member_card};
use peligames_desktop::matrix::{Friend, MatrixPresence, Stage};

/// How many people have their pictures asked for.
const PICTURES: usize = 60;

impl Social {
    pub(super) fn people(
        &self,
        s: &Shell,
        circle: Circle,
        needs: &mut Needs,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let friends = s.matrix_friends();
        let everyone = members(s, &friends, circle);
        let alone = everyone.is_empty();
        let (here, away): (Vec<_>, Vec<_>) = everyone
            .into_iter()
            .filter(|member| self.looks_for(member, cx))
            .partition(|member| member.presence != MatrixPresence::Offline);
        needs.people.extend(here.iter().chain(&away).take(PICTURES).map(|m| m.user.clone()));
        let searching = !self.person.read(cx).content.trim().is_empty();
        let me = s.community.session.user_id.as_deref();
        let stranger = self.stranger(me, cx).filter(|_| here.is_empty() && away.is_empty());
        let stranger = stranger.map(|user| {
            needs.people.push(user.clone());
            let member = members::member(s, &friends, &user);
            self.person(s, circle, member, &friends, look, cx)
        });
        let nothing = (searching && stranger.is_none() && here.is_empty() && away.is_empty())
            .then(|| look.note(look.text(s, "nobody_found")));
        let nobody = here.is_empty().then(|| match circle {
            Circle::Everyone => look.note(look.text(s, "nobody")),
            Circle::Friends if alone => {
                look.note(look.text(s, "no_chats")).child(div().child(look.text(s, "find_chats")))
            }
            Circle::Friends => look
                .note(look.text(s, "no_friend_online"))
                .child(div().child(look.text(s, "when_online"))),
        });
        let here_empty = here.is_empty();
        let line = |member: Member| self.person(s, circle, member, &friends, look, cx);
        let online = group(look, look.text(s, "online"), here.into_iter().map(line).collect());
        let offline = (!away.is_empty()).then(|| {
            let lines = away.into_iter().map(|member| line(member).opacity(0.75)).collect();
            group(look, look.text(s, "offline"), lines)
        });
        let mut waiting = vec![];
        if circle == Circle::Friends {
            for (stage, title) in [(Stage::Received, "requests"), (Stage::Asked, "invites")] {
                let users = friends.iter().filter(|friend| friend.stage == stage);
                let lines: Vec<_> = users
                    .map(|friend| {
                        needs.people.push(friend.user.clone());
                        line(members::member(s, &friends, &friend.user))
                    })
                    .collect();
                if !lines.is_empty() {
                    waiting.push(group(look, look.shared(s, title), lines));
                }
            }
        }
        let invites = waiting.split_off(waiting.len().min(1));
        div()
            .flex()
            .flex_col()
            .gap(look.px(18.))
            .child(self.circles(s, circle, look, cx))
            .child(self.person_field(look, cx))
            .children(waiting)
            .children(stranger)
            .children(nothing)
            .children((!searching || !here_empty).then(|| online.children(nobody)))
            .children(offline)
            .children(invites)
    }

    /// The tabs, with whether the one that is open is what the panel shows.
    fn circles(&self, s: &Shell, open: Circle, look: Look, cx: &Context<Self>) -> Div {
        let accent = look.accent;
        let tabs = [
            (Circle::Friends, "social-tab-friends", look.text(s, "chats")),
            (Circle::Everyone, "social-tab-everyone", look.text(s, "everyone")),
        ];
        let tabs = tabs.map(|(circle, id, name)| {
            let chosen = circle == open;
            div()
                .id(id)
                .debug_selector(move || id.into())
                .flex_1()
                .h(look.px(34.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(look.px(9.))
                .cursor_pointer()
                .font_weight(FontWeight::SEMIBOLD)
                .map(|d| {
                    if chosen {
                        d.bg(accent.opacity(0.2))
                    } else {
                        d.text_color(look.muted).hover(move |d| d.bg(accent.opacity(0.1)))
                    }
                })
                .child(name)
                .on_click(cx.listener(move |s, _, _, cx| s.show(View::Members(circle), cx)))
        });
        let shown = Circle::of(s) == open;
        let choice = if shown {
            look.row(7.)
                .h(look.px(32.))
                .justify_center()
                .child(icon_colored("check", accent).size(look.px(14.)))
                .child(look.note(look.text(s, "shown_in_panel")))
                .into_any_element()
        } else {
            look.button("social-show-circle", "community", look.text(s, "show_in_panel"), false)
                .justify_center()
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Circle(open))))
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap(look.px(9.))
            .child(
                look.row(4.)
                    .p(look.px(4.))
                    .rounded(look.px(12.))
                    .border_1()
                    .border_color(look.border)
                    .bg(look.surface)
                    .children(tabs),
            )
            .child(choice)
    }

    /// The button that opens the conversation with `user`, with how many messages wait there.
    fn talk_button(
        &self,
        s: &Shell,
        user: &str,
        friend: Option<&Friend>,
        circle: Circle,
        look: Look,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let unread = friend.map_or(0, |friend| s.unread_of(friend));
        let (user, new) = (user.to_owned(), friend.is_none());
        let id = format!("social-talk-{user}");
        look.button(id, "community-comment", look.text(s, "talk"), true)
            .children((unread > 0).then(|| look.count(unread)))
            .on_click(cx.listener(move |s, _, _, cx| {
                if new {
                    cx.emit(Event::Friend(user.clone(), FriendChange::Add));
                }
                s.open_chat(user.clone(), circle, cx);
            }))
    }

    /// Someone, with the way to talk.
    fn person(
        &self,
        s: &Shell,
        circle: Circle,
        member: Member,
        friends: &[Friend],
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let user = member.user.clone();
        let card = s.member_card(&user);
        let backdrop = member_card::backdrop_of(card);
        let friend = friends.iter().find(|friend| friend.user == user);
        let since = s.community.friends.waiting_since(&user);
        let asks = |button: Stateful<Div>, change: FriendChange| {
            let user = user.clone();
            member_card::solid(backdrop, look.px(10.), cx).flex_shrink_0().child(
                button
                    .relative()
                    .children(look.working(since, 8., s.preferences.reduce_motion))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(Event::Friend(user.clone(), change.clone()));
                    })),
            )
        };
        let talk = || {
            let button = self.talk_button(s, &user, friend, circle, look, cx);
            member_card::solid(backdrop, look.px(10.), cx).flex_shrink_0().child(button)
        };
        let small = |name: &str, icon: &str, key: &str| {
            look.icon_button(format!("social-{name}-{user}"), icon, look.shared(s, key))
        };
        let buttons = match friend.map(|friend| (friend.stage, friend.room.clone())) {
            Some((Stage::Asked, room)) if circle == Circle::Friends => {
                let cancel = small("cancel", "close", "cancel_invite");
                vec![talk(), asks(cancel, FriendChange::Leave { room })]
            }
            None | Some((Stage::Friends | Stage::Asked, _)) => vec![talk()],
            Some((Stage::Received, room)) => {
                let id = format!("social-accept-{user}");
                let accept = look.button(id, "check", look.shared(s, "accept"), true);
                vec![
                    asks(accept, FriendChange::Accept { room: room.clone() }),
                    asks(small("refuse", "close", "refuse"), FriendChange::Leave { room }),
                ]
            }
        };
        member_row(s, member, card, look, cx).children(buttons)
    }
}

fn group(look: Look, title: String, lines: Vec<Div>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(look.px(4.))
        .child(
            look.note(format!("{title} · {}", lines.len()))
                .pb(look.px(4.))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .children(lines)
}
