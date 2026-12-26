//! Session domain: state, sync lifecycle, disconnected CRT welcome terminal, status bar, and popovers.
pub mod state;
mod status_bar;
mod user_menu;
mod welcome;
pub use state::*;

use crate::state::Shell;
use gpui::{AnyElement, Context};

impl Shell {
    pub(super) fn session_popovers(
        &mut self,
        cx: &mut Context<Self>,
        layers: &mut Vec<AnyElement>,
    ) {
        self.push_user_menu_modal(cx, layers);
    }
}
