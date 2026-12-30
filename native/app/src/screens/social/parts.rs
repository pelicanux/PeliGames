//! The pieces that the parts of the panel share.
use super::*;
use crate::{
    screens::community::{media::avatar_tile, moving::Moving},
    widgets::{
        member_card,
        progress_outline::{Progress, progress_outline},
    },
};
use peligames_desktop::matrix::chat::{Frame, MemberCard, MemberKind};
use std::time::Instant;

/// The colors and the scale of the panel.
#[derive(Clone, Copy)]
pub(crate) struct Look {
    pub scale: f32,
    /// How wide what is being drawn is, before the scale.
    pub wide: f32,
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
            wide: WIDTH,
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

    /// The text of a post that has nothing else.
    pub fn large<E: Styled>(self, element: E) -> E {
        element.text_size(self.px(16.)).line_height(self.px(24.))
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

    /// What sends something, full of color once there is something to send.
    pub fn sender(
        self,
        id: impl Into<SharedString>,
        label: Option<String>,
        ready: bool,
    ) -> Stateful<Div> {
        let (id, accent) = (id.into(), self.accent);
        let selector = id.to_string();
        let ink = match ready {
            true if accent.l > 0.66 => black().opacity(0.85),
            true => white(),
            false => self.muted,
        };
        let labelled = label.is_some();
        self.row(8.)
            .id(id)
            .debug_selector(move || selector)
            .justify_center()
            .flex_shrink_0()
            .h(self.px(32.))
            .map(|d| if labelled { d.px(self.px(16.)) } else { d.w(self.px(32.)) })
            .rounded_full()
            .bg(if ready { accent } else { self.muted.opacity(0.14) })
            .when(ready, |d| d.cursor_pointer().hover(move |d| d.bg(accent.opacity(0.82))))
            .text_color(ink)
            .font_weight(FontWeight::SEMIBOLD)
            .children(label)
            .child(icon_colored("community-send", ink).size(self.px(16.)))
    }

    /// A small drawing to press, whose name is seen under the mouse.
    pub fn icon_button(
        self,
        id: impl Into<SharedString>,
        icon: &str,
        name: String,
    ) -> Stateful<Div> {
        self.drawing(id.into(), name, 28., 0.18)
            .rounded(self.px(8.))
            .child(icon_colored(icon, self.muted).size(self.px(15.)))
    }

    /// A round button over a picture of any color.
    pub fn over_picture(
        self,
        id: impl Into<SharedString>,
        icon: &str,
        name: String,
        side: f32,
    ) -> Stateful<Div> {
        self.drawing(id.into(), name, side, 0.5)
            .rounded_full()
            .bg(black().opacity(0.58))
            .child(icon_colored(icon, white()).size(self.px(side * 0.53)))
    }

    /// Something that is added to what is being written.
    pub fn tool(
        self,
        id: impl Into<SharedString>,
        icon: &str,
        name: String,
        open: bool,
    ) -> Stateful<Div> {
        let accent = self.accent;
        self.drawing(id.into(), name, 34., 0.18)
            .rounded_full()
            .when(open, |d| d.bg(accent.opacity(0.22)))
            .child(icon_colored(icon, accent).size(self.px(19.)))
    }

    /// What is seen under the mouse.
    pub fn hint(self, name: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
        let name = name.into();
        move |_, cx| cx.new(|_| Name(name.clone())).into()
    }

    fn drawing(self, id: SharedString, name: String, side: f32, lit: f32) -> Stateful<Div> {
        let accent = self.accent;
        let (selector, name) = (id.to_string(), SharedString::from(name));
        div()
            .id(id)
            .debug_selector(move || selector)
            .flex_shrink_0()
            .size(self.px(side))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |d| d.bg(accent.opacity(lit)))
            .when(!name.is_empty(), |d| d.tooltip(self.hint(name)))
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

    /// The button of a file that is on its way: how much already went and, under the mouse, the
    /// way to `cancel` it.
    pub fn moving_button(
        self,
        id: &'static str,
        moving: &Moving,
        cancel: String,
        language: &str,
        still: bool,
    ) -> Stateful<Div> {
        let accent = self.accent;
        let line = moving.line().map(|line| progress_outline(line, self.px(10.), accent, still));
        let face = || self.row(7.).justify_center().absolute().inset_0();
        div()
            .id(id)
            .debug_selector(move || id.into())
            .group(id)
            .relative()
            .flex_shrink_0()
            .h(self.px(32.))
            .w(self.px(170.))
            .rounded(self.px(10.))
            .border_1()
            .border_color(accent.opacity(0.3))
            .bg(accent.opacity(0.12))
            .cursor_pointer()
            .hover(move |d| d.bg(accent.opacity(0.24)))
            .font_weight(FontWeight::SEMIBOLD)
            .child(face().group_hover(id, |d| d.invisible()).child(moving.text(language)))
            .child(
                face()
                    .invisible()
                    .group_hover(id, |d| d.visible())
                    .child(icon_colored("close", accent).size(self.px(15.)))
                    .child(cancel),
            )
            .children(line)
    }

    /// The picture of someone, with the frame of a member.
    pub fn avatar(self, s: &Shell, user: &str, side: f32) -> Div {
        let frame = s.member_card(user).map_or(Frame::None, |card| card.style.frame);
        self.picture(s, user, side, frame)
    }

    pub fn picture(self, s: &Shell, user: &str, side: f32, frame: Frame) -> Div {
        let picture = s.community.media.avatars.get(user).cloned().flatten();
        let side = (side * self.scale).round();
        let name = s.community.short_name(user);
        let radius = member_card::picture_radius(frame, side);
        let tile = avatar_tile(picture, &name, side, radius, self.border, white(), side * 0.36);
        member_card::framed(tile, frame, side)
    }

    /// The name of someone and, for a member, its letters and its seal.
    pub fn name(self, s: &Shell, name: String, card: Option<MemberCard>, cx: &App) -> Div {
        let style = card.map(|card| card.style).unwrap_or_default();
        let still = s.preferences.reduce_motion;
        let shown = card.filter(|card| card.style.seal);
        let seal = shown.map(|card| self.seal(s, card.kind));
        let cartridge = shown.and_then(|card| card.cartridge);
        self.row(7.)
            .min_w_0()
            .font_weight(FontWeight::SEMIBOLD)
            .child(member_card::name(name, style.name, self.px(13.5), still, cx))
            .children(seal)
            .children(cartridge.map(|it| member_card::cartridge::beside_name(it, self.scale)))
    }

    pub fn seal(self, s: &Shell, kind: MemberKind) -> Div {
        let key = if kind == MemberKind::Creator { "seal_creator" } else { "seal_member" };
        member_card::seal(kind, self.text(s, key), self.scale)
    }

    /// The size and the text of an empty field, which follow the scale and the language.
    pub fn settle(
        self,
        field: &Entity<TextInput>,
        placeholder: String,
        letters: f32,
        cx: &mut App,
    ) {
        field.update(cx, |field, cx| {
            field.compact_font_size = letters * self.scale;
            field.compact_line_height = Some((letters + 7.) * self.scale);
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
pub(super) struct Name(pub SharedString);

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
