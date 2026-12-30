//! The pieces that the parts of the panel share.
use super::*;
use crate::{
    screens::community::media::avatar_tile,
    widgets::{
        member_card,
        progress_outline::{Progress, progress_outline},
    },
};
use peligames_desktop::matrix::chat::{Frame, MemberCard, MemberKind};
use std::time::Instant;

/// The colors and the scale of the panel.
#[derive(Clone, Copy)]
pub(super) struct Look {
    pub scale: f32,
    pub accent: Hsla,
    pub muted: Hsla,
    pub surface: Hsla,
    pub border: Hsla,
}

impl Look {
    pub fn of(scale: f32, cx: &App) -> Self {
        let colors = palette(cx);
        let of = |color| Hsla::from(rgb(color));
        Self {
            scale,
            accent: of(colors.accent),
            muted: of(colors.muted),
            surface: of(colors.surface),
            border: of(colors.border),
        }
    }

    pub fn px(self, size: f32) -> Pixels {
        px(size * self.scale)
    }

    pub fn text(self, s: &Shell, key: &str) -> String {
        s.i18n.section("social", key)
    }

    /// A text that the full screen also has.
    pub fn shared(self, s: &Shell, key: &str) -> String {
        s.i18n.section("full-screen", key)
    }

    pub fn row(self, gap: f32) -> Div {
        div().flex().items_center().gap(self.px(gap))
    }

    pub fn note(self, text: String) -> Div {
        div().text_size(self.px(11.5)).line_height(self.px(16.)).text_color(self.muted).child(text)
    }

    pub fn button(
        self,
        id: impl Into<SharedString>,
        icon: &str,
        label: String,
        primary: bool,
    ) -> Stateful<Div> {
        let (id, accent) = (id.into(), self.accent);
        let selector = id.to_string();
        self.row(7.)
            .id(id)
            .debug_selector(move || selector)
            .relative()
            .flex_shrink_0()
            .h(self.px(32.))
            .px(self.px(12.))
            .rounded(self.px(10.))
            .border_1()
            .border_color(if primary { accent.opacity(0.5) } else { self.border })
            .bg(if primary { accent.opacity(0.18) } else { self.surface })
            .cursor_pointer()
            .hover(move |d| d.bg(accent.opacity(0.3)))
            .font_weight(FontWeight::SEMIBOLD)
            .child(icon_colored(icon, accent).size(self.px(15.)))
            .child(label)
    }

    /// A small drawing to press, whose name is seen once it asks to be sure.
    pub fn icon_button(
        self,
        id: impl Into<SharedString>,
        icon: &str,
        name: String,
    ) -> Stateful<Div> {
        let (id, accent) = (id.into(), self.accent);
        let selector = id.to_string();
        let anchor = name.clone();
        div()
            .id(id)
            .debug_selector(move || selector)
            .flex_shrink_0()
            .size(self.px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(self.px(8.))
            .cursor_pointer()
            .hover(move |d| d.bg(accent.opacity(0.18)))
            .tooltip(move |_, cx| cx.new(|_| Name(anchor.clone().into())).into())
            .child(icon_colored(icon, self.muted).size(self.px(15.)))
    }

    /// The line around what waits for the server.
    pub fn working(
        self,
        since: Option<Instant>,
        radius: f32,
        still: bool,
    ) -> Option<impl IntoElement> {
        let radius = self.px(radius);
        since.map(|since| progress_outline(Progress::Unknown { since }, radius, self.accent, still))
    }

    /// The picture of someone, with the frame of a member.
    pub fn avatar(self, s: &Shell, user: &str, side: f32) -> Div {
        let frame = s.member_card(user).map_or(Frame::None, |card| card.style.frame);
        self.picture(s, user, side, frame)
    }

    pub fn picture(self, s: &Shell, user: &str, side: f32, frame: Frame) -> Div {
        let picture = s.community.media.avatars.get(user).cloned().flatten();
        let side = side * self.scale;
        let name = s.community.short_name(user);
        let radius = member_card::picture_radius(frame, side);
        let tile = avatar_tile(picture, &name, side, radius, self.border, white(), side * 0.36);
        member_card::framed(tile, frame, side)
    }

    /// The name of someone and, for a member, its letters and its seal.
    pub fn name(self, s: &Shell, name: String, card: Option<MemberCard>, cx: &App) -> Div {
        let style = card.map(|card| card.style).unwrap_or_default();
        let still = s.preferences.reduce_motion;
        let seal = card.filter(|card| card.style.seal).map(|card| self.seal(s, card.kind));
        self.row(7.)
            .min_w_0()
            .font_weight(FontWeight::SEMIBOLD)
            .child(member_card::name(name, style.name, self.px(13.5), still, cx))
            .children(seal)
    }

    pub fn seal(self, s: &Shell, kind: MemberKind) -> Div {
        let key = if kind == MemberKind::Creator { "seal_creator" } else { "seal_member" };
        member_card::seal(kind, self.text(s, key), self.scale)
    }

    /// The size and the text of an empty field, which follow the scale and the language.
    pub fn settle(self, field: &Entity<TextInput>, placeholder: String, cx: &mut App) {
        field.update(cx, |field, cx| {
            field.compact_font_size = 13. * self.scale;
            field.compact_line_height = Some(20. * self.scale);
            field.set_placeholder(placeholder, cx);
        });
    }

    /// The frame of a field, where the mouse also gives it the focus.
    pub fn field(self, id: &'static str, field: &Entity<TextInput>, cx: &App) -> Stateful<Div> {
        let focus = field.focus_handle(cx);
        self.row(8.)
            .id(id)
            .debug_selector(move || id.into())
            .relative()
            .h(self.px(36.))
            .px(self.px(12.))
            .rounded(self.px(10.))
            .border_1()
            .border_color(self.border)
            .bg(self.surface)
            .cursor_text()
            .on_click(move |_, window, _| window.focus(&focus))
            .child(div().flex_1().min_w_0().child(field.clone()))
    }
}

/// The name of a drawing, for the mouse that stops over it.
struct Name(SharedString);

impl Render for Name {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = palette(cx);
        div()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(7.))
            .border_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.surface))
            .text_size(px(12.))
            .text_color(rgb(colors.text))
            .child(self.0.clone())
    }
}
