//! The friends of the Matrix account, for the interface.
use crate::{DesktopServices, proton::runtime};
use peligames_core::matrix::friends::{Signal, add_friend, leave_friend, tell_status};

impl DesktopServices {
    /// Invites `user` to be a friend. Returns the room of the friendship.
    pub fn matrix_add_friend(&self, user: &str) -> Result<String, String> {
        runtime()?.block_on(add_friend(user))
    }

    pub fn matrix_leave_friend(&self, room: &str) -> Result<(), String> {
        runtime()?.block_on(leave_friend(room))
    }

    pub fn matrix_tell_friends(&self, users: &[String], signal: Signal) -> Result<(), String> {
        runtime()?.block_on(tell_status(users, signal))
    }
}
