//! The panel of a friend, with what can be done together, and the one with the status of the
//! person.
use super::{
    super::{
        appearance,
        line::{Choice, Line, choice},
    },
    *,
};
use crate::screens::{
    community::{call::VoicePhase, friends::FriendChange},
    library::model,
};
use peligames_desktop::{
    matrix::{
        Friend, MatrixPresence, Stage,
        chat::{CardStyle, NameStyle},
    },
    monitoring::normalize_search,
};

const ACCEPT: &str = "full-screen-friend-accept";
const REFUSE: &str = "full-screen-friend-refuse";
const CALL: &str = "full-screen-friend-call";
const HANG_UP: &str = "full-screen-friend-hang-up";
const FOLLOW: &str = "full-screen-friend-follow";
const INVITE: &str = "full-screen-friend-invite";
const PLAY: &str = "full-screen-friend-play";
const SHARE: &str = "full-screen-status-game";
const STATUS: &str = "full-screen-status-";
const CARD_NAME: &str = "full-screen-card-name";
const CARD_FRAME: &str = "full-screen-card-frame";
const CARD_BACKDROP: &str = "full-screen-card-backdrop";
const CARD_SEAL: &str = "full-screen-card-seal";
/// The parts of the look of a member. Each press goes to the next choice.
const CARD: [(&str, &str, &str); 4] = [
    (CARD_NAME, "library-edit", "card_name"),
    (CARD_FRAME, "interface-image", "card_frame"),
    (CARD_BACKDROP, "interface", "card_backdrop"),
    (CARD_SEAL, "hub-heart", "card_seal"),
];
/// The ones of the preferences, with their texts.
const CHOICES: [(&str, &str, MatrixPresence); 4] = [
    ("online", "online", MatrixPresence::Online),
    ("unavailable", "away", MatrixPresence::Idle),
    ("dnd", "busy_person", MatrixPresence::Dnd),
    ("offline", "invisible", MatrixPresence::Offline),
];

fn friend(s: &Shell, user: &str) -> Option<Friend> {
    s.matrix_friends().into_iter().find(|friend| friend.user == user)
}

/// The game that a friend is playing, when it is also in this library.
fn same_game(s: &Shell, friend: &Friend) -> Option<String> {
    let name = normalize_search(friend.game.as_deref()?);
    let game = s.games.iter().find(|game| normalize_search(&game.info.name) == name)?;
    Some(model::identity(game).to_string())
}

impl FullScreen {
    /// The name of the friend and what can be done, or nothing when it is no longer one.
    pub(in super::super) fn person_lines(
        &self,
        s: &Shell,
        user: &str,
        cx: &App,
    ) -> Option<(String, Vec<Line>)> {
        let friend = friend(s, user)?;
        let text = |key: &str| self.text(key, cx);
        let since = s.community.friends.waiting_since(user);
        let line =
            |id, icon, label| Line::Choice(Choice { busy: since, ..choice(id, icon, label, cx) });
        let mut lines = vec![Line::Text(doing_line(s, &friend))];
        match friend.stage {
            Stage::Received => {
                lines.push(line(ACCEPT, "interface-check", text("accept")));
                lines.push(line(REFUSE, "close", text("refuse")));
            }
            Stage::Asked => lines.push(line(REFUSE, "close", text("cancel_invite"))),
            Stage::Friends => {
                let call = &s.community.call;
                let here = call.voice_phase != VoicePhase::Idle
                    && call.voice_room.as_ref() == Some(&friend.room);
                lines.push(Line::Choice(if here {
                    choice(HANG_UP, "matrix-leave", text("call_leave"), cx)
                } else if s.friend_is_calling(&friend) {
                    choice(CALL, "matrix-headphones", text("call_enter"), cx)
                } else {
                    choice(CALL, "matrix-headphones", text("call_friend"), cx)
                }));
                if let Some((_, name)) = s.call_invitation(user) {
                    let label = text("enter_channel").replace("{name}", &name);
                    lines.push(Line::Choice(choice(FOLLOW, "matrix-speaker", label, cx)));
                }
                if let Some((_, name)) = s.current_voice_channel() {
                    let label = text("invite_to_channel").replace("{name}", &name);
                    lines.push(Line::Choice(choice(INVITE, "matrix-speaker", label, cx)));
                }
                if same_game(s, &friend).is_some() {
                    lines.push(Line::Choice(choice(PLAY, "library-play", text("play_too"), cx)));
                }
                lines.push(Line::Heading(String::new()));
                let sure = self.community.sure.as_ref().is_some_and(|sure| sure == REFUSE);
                let label = if sure { "sure_remove_friend" } else { "remove_friend" };
                lines.push(line(REFUSE, "library-trash", text(label)));
            }
        }
        Some((s.community.short_name(user), lines))
    }

    pub(in super::super) fn confirm_person(
        &mut self,
        user: &str,
        id: &SharedString,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(shell) = self.shell.upgrade() else {
            return false;
        };
        let s = shell.read(cx);
        let Some(friend) = friend(s, user) else {
            return false;
        };
        let (room, user) = (friend.room.clone(), user.to_owned());
        let ask = match id.as_ref() {
            ACCEPT => Ask::Friend(user, FriendChange::Accept { room }),
            REFUSE => {
                if friend.stage == Stage::Friends && !self.community.is_sure(id) {
                    return true;
                }
                Ask::Friend(user, FriendChange::Leave { room })
            }
            CALL => Ask::Call(room),
            HANG_UP => Ask::LeaveCall,
            FOLLOW => match s.call_invitation(&user) {
                Some((room, _)) => Ask::Call(room),
                None => return false,
            },
            INVITE => Ask::Invite(user),
            PLAY => {
                let Some(game) = same_game(s, &friend) else {
                    return false;
                };
                self.side = None;
                cx.emit(Event::OpenGame(game));
                return true;
            }
            _ => return false,
        };
        cx.emit(Event::Community(ask));
        true
    }

    pub(in super::super) fn status_lines(&self, s: &Shell, cx: &App) -> Vec<Line> {
        let now = s.matrix_presence_choice();
        let mut lines: Vec<_> = CHOICES
            .into_iter()
            .map(|(value, label, presence)| {
                Line::Choice(Choice {
                    id: format!("{STATUS}{value}").into(),
                    icon: div()
                        .size(px(14.))
                        .rounded_full()
                        .bg(rgb(crate::screens::community::crt::presence_color(presence)))
                        .into_any_element(),
                    label: self.text(label, cx),
                    note: String::new(),
                    chosen: presence == now,
                    busy: None,
                    line: None,
                })
            })
            .collect();
        lines.push(Line::Heading(self.text("friends_see", cx)));
        let shares = s.preferences.connections.matrix_sharing;
        lines.push(Line::Choice(Choice {
            chosen: shares,
            note: self.text(if shares { "on" } else { "off" }, cx),
            ..choice(SHARE, "menu-gamepad", self.text("share_game", cx), cx)
        }));
        lines.push(Line::Heading(s.i18n.section("social", "my_card")));
        if s.discord_entitled() {
            let style = s.preferences.matrix.card.unwrap_or_default();
            lines.extend(CARD.into_iter().map(|(id, icon, label)| {
                let note = s.i18n.section("social", &part_of_card(style, id));
                let label = s.i18n.section("social", label);
                Line::Choice(Choice { note, ..choice(id, icon, label, cx) })
            }));
        } else {
            lines.push(Line::Text(s.i18n.section("social", "card_only_members")));
            lines.extend(appearance::invitation(s, cx));
        }
        lines
    }

    pub(in super::super) fn confirm_status(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let ask = if id == SHARE {
            Ask::ShareGame
        } else if CARD.iter().any(|(part, ..)| *part == id) {
            let Some(shell) = self.shell.upgrade() else {
                return false;
            };
            let style = shell.read(cx).preferences.matrix.card.unwrap_or_default();
            Ask::Card(turned(style, id))
        } else {
            let value = id.strip_prefix(STATUS).unwrap_or_default();
            match CHOICES.iter().find(|(known, ..)| *known == value) {
                Some((value, ..)) => Ask::Presence(value),
                None => return false,
            }
        };
        cx.emit(Event::Community(ask));
        true
    }
}

/// The one after `now`, and the first after the last.
fn after<T: Copy + PartialEq>(all: &[T], now: T) -> T {
    let index = all.iter().position(|one| *one == now).unwrap_or_default();
    all[(index + 1) % all.len()]
}

fn turned(mut style: CardStyle, part: &str) -> CardStyle {
    match part {
        CARD_NAME => style.name = after(&NameStyle::ALL, style.name),
        CARD_FRAME => style.frame = after(&Frame::ALL, style.frame),
        CARD_BACKDROP => style.backdrop = after(&Backdrop::ALL, style.backdrop),
        _ => style.seal = !style.seal,
    }
    style
}

/// The text of what is chosen for a part of the look.
fn part_of_card(style: CardStyle, part: &str) -> String {
    match part {
        CARD_NAME => format!("name_{}", style.name.key()),
        CARD_FRAME => format!("frame_{}", style.frame.key()),
        CARD_BACKDROP => format!("backdrop_{}", style.backdrop.key()),
        _ if style.seal => "seal_on".into(),
        _ => "seal_off".into(),
    }
}

fn doing_line(s: &Shell, friend: &Friend) -> String {
    super::friends::doing(s, friend).0
}
