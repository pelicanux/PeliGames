//! The way to become a member, beside each thing that only members have.
use crate::{
    navigation::{NavDestination, Route, SettingsPage},
    screens::social::Look,
    state::Shell,
};
use gpui::{prelude::*, *};
use peligames_desktop::connections::Service;

impl Shell {
    /// Opens the page of the channel where a membership is chosen.
    pub(crate) fn member_join(&self, place: &str, look: Look, cx: &Context<Self>) -> Stateful<Div> {
        look.button(format!("{place}-join"), "youtube", look.text(self, "card_join"), true)
            .on_click(cx.listener(|s, _, _, cx| {
                s.activate_navigation(Route::Membership.into(), cx);
            }))
    }

    /// The same, and where who already is a member says so.
    pub(crate) fn member_invitation(&self, place: &str, look: Look, cx: &Context<Self>) -> Div {
        let id = format!("{place}-discord");
        let connect = look.button(id, "discord", look.text(self, "card_connect"), false).on_click(
            cx.listener(|s, _, _, cx| {
                s.close_matrix_settings(cx);
                s.connections.tab = Service::Discord;
                s.activate_navigation(NavDestination::Settings(SettingsPage::Connections), cx);
            }),
        );
        look.row(8.).flex_wrap().child(self.member_join(place, look, cx)).child(connect)
    }
}
