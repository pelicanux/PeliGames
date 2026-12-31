//! What the shell does for the panel of the community.
use super::*;
use crate::navigation::{NavDestination, Route};
use peligames_desktop::matrix::ROOM;

pub(crate) fn attach(cx: &mut Context<Shell>) -> Entity<Social> {
    let shell = cx.weak_entity();
    let social = cx.new(|cx| Social::new(shell, cx));
    cx.subscribe(&social, |shell, _, event, cx| shell.answer_social(event.clone(), cx)).detach();
    social
}

impl Shell {
    pub(crate) fn toggle_social(&mut self, cx: &mut Context<Self>) {
        let reduced = self.preferences.reduce_motion;
        self.hints.close();
        self.social.update(cx, |social, cx| {
            let open = !social.is_open();
            social.still = reduced;
            social.turn(open, cx);
        });
        cx.notify();
    }

    /// Asks who is of the community, to know who of them is around.
    pub(crate) fn meet_community(&mut self, cx: &mut Context<Self>) {
        if self.community.channels.rooms.get(ROOM).is_some_and(|room| room.info.joined) {
            self.refresh_room_members(ROOM.into(), cx);
        }
    }

    fn answer_social(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Opened => {
                self.ensure_matrix_active(cx);
                self.community.gallery.forget_wish();
                self.renew_card(cx);
                self.meet_community(cx);
                self.read_temporary_rooms(true, cx);
                self.bring_social(cx);
            }
            Event::Load => self.bring_social(cx),
            Event::Like(post) => self.toggle_like(post, cx),
            Event::Change(change) => {
                let asked = change.clone();
                let done = move |shell: &mut Self, cx: &mut Context<Self>| {
                    shell.tell_gallery_change(&asked, cx);
                    shell.social.update(cx, |social, cx| social.changed(&asked, cx));
                };
                self.change_gallery(change, done, cx);
            }
            Event::CancelPost => {
                self.community.gallery.cancel_post();
                cx.notify();
            }
            Event::Play(post) => self.play_video(&post, cx),
            Event::Connect => self.leave_social(Route::Community.into(), cx),
            Event::Width(width) => {
                self.preferences.matrix.panel_width = width;
                self.save_preferences(cx);
            }
            Event::Circle(circle) => {
                self.preferences.matrix.panel_friends = circle == members::Circle::Friends;
                self.save_preferences(cx);
                cx.notify();
            }
            Event::Friend(user, change) => self.change_friendship(user, change, cx),
            Event::Talk(user, change) => {
                let to = user.clone();
                let arrived = move |shell: &mut Self, piece: &_, cx: &mut Context<Self>| {
                    shell.social.update(cx, |social, cx| social.arrived(&to, piece, cx));
                };
                self.change_talk(user, change, arrived, cx);
            }
            Event::OpenRoom(name) => self.open_temporary_room(&name, cx),
            Event::EnterRoom(room) => self.enter_temporary_room(room, cx),
            Event::Call(ask) => self.answer_call(ask, cx),
            Event::OpenChat => self.open_chat_from_social(cx),
            Event::CloseRoom(room) => self.close_temporary_room(&room, cx),
            Event::Folder(path) => {
                if let Err(error) = self.services.open_game_folder(&path.to_string_lossy()) {
                    self.push_notice("error", None, error, None, cx);
                }
            }
            Event::Profile => {
                self.leave_social(Route::Community.into(), cx);
                self.open_matrix_settings(cx);
            }
        }
    }

    /// Closes the panel and shows the chat, in the call when there is one.
    pub(super) fn open_chat_from_social(&mut self, cx: &mut Context<Self>) {
        self.social.update(cx, |social, cx| social.close(cx));
        self.open_current_call(cx);
    }

    fn leave_social(&mut self, to: NavDestination, cx: &mut Context<Self>) {
        self.social.update(cx, |social, cx| social.close(cx));
        self.activate_navigation(to, cx);
    }

    fn bring_social(&mut self, cx: &mut Context<Self>) {
        let needs = self.social.read(cx).needs.clone();
        self.bring_community(needs, cx);
    }
}
