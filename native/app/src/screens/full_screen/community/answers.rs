//! What the shell does when the community of the mode asks for something.
use super::*;
use crate::screens::community::friends::FriendChange;
use peligames_desktop::matrix::chat::CardStyle;

/// What the screens of the community ask for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Ask {
    /// A part was opened, and may have something to read.
    Shown(View),
    /// What was just drawn needs pictures or posts that are not here yet.
    Load,
    /// Changes the friendship with someone.
    Friend(String, FriendChange),
    /// Enters the call of a room.
    Call(String),
    LeaveCall,
    Microphone,
    /// Invites a friend to the channel where the person is.
    Invite(String),
    Presence(&'static str),
    ShareGame,
    /// The look of the person, while a member.
    Card(CardStyle),
    Like(String),
    /// Gives up on the post that is on its way.
    CancelPost,
    /// Brings the video of a post to be seen, or cancels it.
    Play(String),
    Change(GalleryChange),
}

impl Shell {
    pub(in super::super) fn answer_community(&mut self, ask: Ask, cx: &mut Context<Self>) {
        match ask {
            Ask::Shown(View::Picking) => self.look_for_screenshots(cx),
            Ask::Shown(view) => {
                self.ensure_matrix_active(cx);
                self.renew_card(cx);
                if view == View::Posts {
                    self.community.gallery.forget_wish();
                    self.load_community(cx);
                }
            }
            Ask::Load => self.load_community(cx),
            Ask::Friend(user, change) => self.change_friendship(user, change, cx),
            Ask::Call(room) => self.enter_friend_call(room, cx),
            Ask::LeaveCall => self.leave_matrix_voice(None, cx),
            Ask::Microphone => self.toggle_matrix_mic(cx),
            Ask::Invite(user) => self.invite_to_current_call(user, cx),
            Ask::Presence(value) => self.set_matrix_presence(value, cx),
            Ask::ShareGame => self.set_connection_preference("sharing", cx),
            Ask::Card(style) => self.choose_card(style, cx),
            Ask::Like(post) => self.toggle_like(post, cx),
            Ask::CancelPost => {
                self.community.gallery.cancel_post();
                cx.notify();
            }
            Ask::Play(post) => self.play_video(&post, cx),
            Ask::Change(change) => {
                let asked = change.clone();
                self.change_gallery(change, move |shell, cx| shell.gallery_changed(asked, cx), cx);
            }
        }
    }

    fn load_community(&mut self, cx: &mut Context<Self>) {
        let needs = self.full_screen.read(cx).community.needs.clone();
        self.bring_community(needs, cx);
    }

    /// Ends the step of the screen that asked for `change`, now that it was done.
    fn gallery_changed(&mut self, change: GalleryChange, cx: &mut Context<Self>) {
        self.tell_gallery_change(&change, cx);
        self.full_screen.update(cx, |screen, cx| {
            match change {
                GalleryChange::Comment { .. } => screen.community.comment.clear(),
                GalleryChange::Edit { .. } => screen.community.edit = None,
                GalleryChange::Post { .. } => {
                    screen.side = None;
                    screen.community.draft = Default::default();
                    if screen.community.view == View::Picking {
                        screen.show_view(View::Posts, cx);
                    }
                }
                GalleryChange::Delete { .. } | GalleryChange::Report { .. } => screen.side = None,
                GalleryChange::Create | GalleryChange::Join => {}
            }
            cx.notify();
        });
    }
}
