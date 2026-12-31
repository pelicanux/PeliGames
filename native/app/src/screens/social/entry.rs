//! The community in the bar of the library: the picture of the person and how many people are around.
use super::*;
use crate::{
    navigation::NavDestination,
    screens::{community::crt::presence_color, dock::catalog::AppInfo},
    widgets::{icons::icon, member_card, neon},
};
use peligames_desktop::matrix::{MatrixPresence, ROOM, chat::Backdrop};

/// The drawing of the community until there is an account.
const ICON: &str = "matrix-people";
const PHOTO: f32 = 26.;
/// The width of the button where the library has the room of `ROOMY`.
const WIDE: f32 = 242.;
/// What the count takes of the end of the button.
const COUNTED: f32 = 42.;
const ROOMY: f32 = 980.;

impl Shell {
    /// How many people of the community are around, once that is known.
    fn community_online(&self) -> Option<usize> {
        self.community.session.user_id.as_ref()?;
        let known = self.community.channels.rooms.get(ROOM).is_some_and(|r| !r.members.is_empty());
        known.then(|| members::online(self))
    }

    pub(crate) fn community_hint(&self) -> String {
        let text = |key| self.i18n.section("social", key);
        match self.community_online() {
            None => text("entry_hint"),
            Some(0) => text("entry_nobody"),
            Some(1) => text("entry_one"),
            Some(online) => text("entry_many").replace("{n}", &online.to_string()),
        }
    }

    pub(crate) fn community_info(&self) -> AppInfo {
        AppInfo {
            target: NavDestination::Social,
            icon: ICON,
            name: self.i18n.section("social", "title"),
            description: self.community_hint(),
        }
    }

    /// The button of the library: the person when the account is connected, over the backdrop of
    /// their card, and how many people are around.
    pub(crate) fn social_button(
        &self,
        room: f32,
        labeled: bool,
        small: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let (surface, accent) = (Hsla::from(rgb(p.surface)), Hsla::from(rgb(p.accent)));
        let open = self.social.read(cx).is_open();
        let info = self.community_info();
        let me = self.community.session.user_id.as_deref();
        let backdrop = member_card::backdrop_of(me.and_then(|me| self.member_card(me)));
        let ink = member_card::ink(backdrop).map(|[ink, _]| ink);
        let picture = match me {
            Some(me) => Look::of(1., cx).avatar(self, me, PHOTO).into_any_element(),
            None => icon(cx, ICON).size(px(20.)).into_any_element(),
        };
        let hint = format!("{}\n{}", info.name, info.description);
        let scale = self.preferences.scale;
        // How many people are around is in the count.
        let line = div()
            .text_size(px(10.5 * scale))
            .line_height(px(13. * scale))
            .font_weight(FontWeight::MEDIUM)
            .when(backdrop == Backdrop::None, |d| d.opacity(0.78))
            .child(member_card::outlined(backdrop, self.i18n.section("social", "entry_hint")));
        let count = self.community_count(backdrop != Backdrop::None, cx).filter(|_| !small);
        let wide = labeled && room > ROOMY;
        // The moon or the sun of the drawing stays beside the count.
        let taken = count.is_some().then(|| px(COUNTED));
        let behind = member_card::backdrop_beside(backdrop, Corners::all(px(13.)), taken);
        let behind = behind.unwrap_or_else(|| div().absolute()).into_any_element();
        self.toolbar_control_drawn("library-social", behind, None, hint, small, cx)
            .debug_selector(|| "social".into())
            .font_weight(FontWeight::BOLD)
            .when(!small, |b| b.w_auto().gap(px(9.)).px(px(if wide { 14. } else { 8. })))
            .when(wide, |b| b.min_w(px(WIDE)))
            .backdrop_blur(px(0.))
            .bg(surface.blend(accent.opacity(if open { 0.28 } else { 0.13 })))
            .border_color(accent.opacity(if open { 0.8 } else { 0.35 }))
            .when(neon::active(cx), neon::primary)
            .when_some(ink, |b, ink| b.text_color(ink))
            .child(picture)
            .when(labeled, |b| {
                b.child(
                    div()
                        .when(wide, |d| d.flex_1())
                        .line_height(px(15. * scale))
                        .child(member_card::outlined(backdrop, info.name))
                        .when(wide, |d| d.child(line)),
                )
            })
            .children(count)
            .on_click(cx.listener(|s, _, _, cx| s.activate_navigation(NavDestination::Social, cx)))
    }

    fn community_count(&self, over_drawing: bool, cx: &App) -> Option<Div> {
        let online = self.community_online().filter(|online| *online > 0)?;
        let green = Hsla::from(rgb(presence_color(MatrixPresence::Online)));
        let count = if online > 99 { "99+".to_owned() } else { online.to_string() };
        let light = palette(cx).light && !over_drawing;
        let ink = if light { rgb(palette(cx).text).into() } else { green };
        Some(
            div()
                .debug_selector(|| "social-count".into())
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(5.))
                .h(px(20.))
                .px(px(7.))
                .rounded_full()
                .bg(if over_drawing { rgba(0x0a0c16d0).into() } else { green.opacity(0.16) })
                .text_size(px(11.5 * self.preferences.scale))
                .text_color(ink)
                .child(div().size(px(6.)).rounded_full().bg(green))
                .child(count),
        )
    }
}
