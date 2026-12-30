//! The community in the sidebar: the picture of the person and how many people are around.
use super::*;
use crate::{screens::community::crt::presence_color, widgets::member_card};
use peligames_desktop::matrix::{MatrixPresence, ROOM};

/// The drawing of the community until there is an account.
pub(crate) const ICON: &str = "matrix-people";
/// What the photo occupies in the room of an icon.
const PHOTO: f32 = 31.;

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

    /// The person in the place of the drawing, when the account is connected. The light around
    /// it goes with `lit`, from 0 to 1.
    pub(crate) fn community_photo(&self, scale: f32, lit: f32, cx: &App) -> Option<Div> {
        let me = self.community.session.user_id.as_deref()?;
        // In whole pixels, for the frame to be the same on every side.
        let side = (PHOTO * scale).round();
        let photo = Look::of(1., cx).avatar(self, me, side);
        let light = BoxShadow {
            color: Hsla::from(rgb(palette(cx).accent)).opacity(0.75 * lit),
            offset: point(px(0.), px(0.)),
            blur_radius: px(9.),
            spread_radius: px(2.),
        };
        let photo = div().rounded_full().shadow(vec![light]).child(photo);
        let room = div().relative().size(px(32.)).flex_shrink_0();
        Some(room.flex().items_center().justify_center().child(photo))
    }

    /// How many are around, over the corner of the icon where there is no room for the text.
    pub(crate) fn community_count(&self, shown: f32, cx: &App) -> Option<Div> {
        let online = self.community_online().filter(|online| *online > 0 && shown > 0.)?;
        let green = Hsla::from(rgb(presence_color(MatrixPresence::Online)));
        let count = if online > 99 { "99+".to_owned() } else { online.to_string() };
        Some(
            div()
                .debug_selector(|| "social-count".into())
                .min_w(px(17.))
                .h(px(17.))
                .px(px(4.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_2()
                .border_color(rgb(palette(cx).background))
                .bg(green)
                .text_size(px(10.))
                .line_height(px(13.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(0x07140c))
                .opacity(shown)
                .child(count),
        )
    }

    /// How much of the text beside the icon is seen.
    fn community_text(&self, horizontal: bool) -> f32 {
        if horizontal { 0. } else { self.sidebar_frame.labels }
    }

    /// What is behind the community while its text is seen: the backdrop of the card of the person,
    /// or a light one of its own. Without the text it is only an icon among the others.
    pub(crate) fn community_cover(&self, horizontal: bool, cx: &App) -> Option<Div> {
        let text = self.community_text(horizontal);
        if text <= 0. {
            return None;
        }
        let accent = Hsla::from(rgb(palette(cx).accent));
        let radius = px(12.);
        let me = self.community.session.user_id.as_deref();
        let backdrop = member_card::backdrop_of(me.and_then(|me| self.member_card(me)));
        Some(
            div()
                .absolute()
                .inset_0()
                .rounded(radius)
                .bg(accent.opacity(0.10))
                .opacity(text)
                .children(member_card::backdrop(backdrop, Corners::all(radius)))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(radius)
                        .border_1()
                        .border_color(accent.opacity(0.34)),
                ),
        )
    }

    /// What the community has over the item that any destination of the sidebar has.
    pub(crate) fn community_entry(
        &self,
        item: Stateful<Div>,
        horizontal: bool,
        cx: &App,
    ) -> Stateful<Div> {
        let corner = |d: Div| {
            if horizontal { d.top(px(8.)).right(px(-2.)) } else { d.top(px(3.)).left(px(33.)) }
        };
        let count = self.community_count(1. - self.community_text(horizontal), cx);
        item.debug_selector(|| "social".into())
            .children(count.map(|count| corner(div().absolute()).child(count)))
    }
}
