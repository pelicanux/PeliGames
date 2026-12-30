//! What the shell does when the community of the mode asks for something.
use super::*;
use crate::screens::community::friends::FriendChange;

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
    Like(String),
    Change(GalleryChange),
}

impl Shell {
    pub(in super::super) fn answer_community(&mut self, ask: Ask, cx: &mut Context<Self>) {
        match ask {
            Ask::Shown(View::Picking) => self.look_for_screenshots(cx),
            Ask::Shown(view) => {
                self.ensure_matrix_active(cx);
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
            Ask::Like(post) => self.toggle_like(post, cx),
            Ask::Change(change) => {
                let asked = change.clone();
                self.change_gallery(change, move |shell, cx| shell.gallery_changed(asked, cx), cx);
            }
        }
    }

    fn load_community(&mut self, cx: &mut Context<Self>) {
        let needs = self.full_screen.read(cx).community.needs.clone();
        self.fetch_matrix_avatars(needs.people, cx);
        for picture in needs.pictures {
            self.fetch_matrix_picture(picture, false, cx);
        }
        self.community.media.keep_whole(needs.whole.as_deref(), &mut self.retired_images);
        if let Some(picture) = needs.whole {
            self.fetch_matrix_picture(picture, true, cx);
        }
        self.show_thumbnails(needs.files, cx);
        self.wish_posts(needs.posts, cx);
    }

    /// Ends the step of the screen that asked for `change`, now that it was done.
    fn gallery_changed(&mut self, change: GalleryChange, cx: &mut Context<Self>) {
        let said = match change {
            GalleryChange::Post { .. } => Some("posted"),
            GalleryChange::Delete { .. } => Some("post_deleted"),
            GalleryChange::Report { .. } => Some("post_reported"),
            _ => None,
        };
        self.full_screen.update(cx, |screen, cx| {
            match change {
                GalleryChange::Comment { .. } => screen.community.comment.clear(),
                GalleryChange::Post { .. } => {
                    screen.side = None;
                    screen.community.draft = None;
                    if screen.community.view == View::Picking {
                        screen.show_view(View::Posts, cx);
                    }
                }
                GalleryChange::Delete { .. } | GalleryChange::Report { .. } => screen.side = None,
                GalleryChange::Create | GalleryChange::Join => {}
            }
            cx.notify();
        });
        if let Some(said) = said {
            let message = self.i18n.section("full-screen", said);
            self.push_notice("info", None, message, None, cx);
        }
    }
}
