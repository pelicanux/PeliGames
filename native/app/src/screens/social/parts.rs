//! The pieces that the parts of the panel share.
use super::*;
use crate::{
    screens::community::{crt, media::avatar_tile, moving::Moving},
    widgets::{
        hint, member_card,
        progress_outline::{Progress, progress_outline},
    },
};
use peligames_desktop::matrix::chat::{Frame, MemberCard};
use std::{path::Path, time::Instant};

/// The height of the plastic of a cartridge beside two lines of text, to the ends of what is dark
/// behind them.
const BADGE: f32 = 38.;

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

    /// For what is over the screen of the chat, which may be dark even in a light theme.
    pub fn over_chat(scale: f32, cx: &App) -> Self {
        let look = Self::of(scale, cx);
        if !palette(cx).light || !crt::is_terminal() {
            return look;
        }
        let of = |color| Hsla::from(rgb(color));
        Self {
            accent: of(crt::CRT_GREEN),
            muted: of(crt::CRT_MUTED),
            surface: of(crt::CRT_STATUS_BG),
            border: of(crt::CRT_STATUS_BORDER),
            ..look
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

    /// How many new things there are.
    pub fn count(self, count: u32) -> Div {
        let ink = if self.accent.l > 0.66 { black().opacity(0.85) } else { white() };
        let count = if count > 99 { "99+".to_owned() } else { count.to_string() };
        div()
            .flex_shrink_0()
            .min_w(self.px(18.))
            .h(self.px(18.))
            .px(self.px(5.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(self.accent)
            .text_size(self.px(11.))
            .line_height(self.px(18.))
            .font_weight(FontWeight::BOLD)
            .text_color(ink)
            .child(count)
    }

    /// What sends something, full of color once there is something to send.
    pub fn sender(
        self,
        id: impl Into<SharedString>,
        label: Option<String>,
        ready: bool,
    ) -> Stateful<Div> {
        self.pill(id, label, "community-send", ready)
    }

    /// The most seen of the buttons. Without a `label` it is round.
    pub fn pill(
        self,
        id: impl Into<SharedString>,
        label: Option<String>,
        icon: &str,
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
            .child(icon_colored(icon, ink).size(self.px(16.)))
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

    /// A button of the call. It is red while it holds something `off`.
    pub fn control(
        self,
        id: &'static str,
        icon: &str,
        name: String,
        off: bool,
        ready: bool,
    ) -> Stateful<Div> {
        let danger = Hsla::from(rgb(0xff6b7d));
        let ink = if off { danger } else { self.accent };
        self.drawing(id.into(), name, 34., 0.24)
            .rounded(self.px(10.))
            .border_1()
            .border_color(if off { danger.opacity(0.5) } else { self.border })
            .when(off, |d| d.bg(danger.opacity(0.14)))
            .when(!ready, |d| d.opacity(0.45))
            .child(icon_colored(icon, ink).size(self.px(17.)))
    }

    /// One of some things of which a single one is chosen.
    pub fn option(self, id: impl Into<SharedString>, label: String, chosen: bool) -> Stateful<Div> {
        let (id, accent) = (id.into(), self.accent);
        let selector = id.to_string();
        self.row(8.)
            .id(id)
            .debug_selector(move || selector)
            .min_w_0()
            .px(self.px(10.))
            .py(self.px(6.))
            .rounded(self.px(9.))
            .border_1()
            .border_color(if chosen { accent.opacity(0.6) } else { transparent_black() })
            .when(chosen, |d| d.bg(accent.opacity(0.14)))
            .cursor_pointer()
            .hover(move |d| d.bg(accent.opacity(0.2)))
            .child(div().flex_1().min_w_0().truncate().child(label))
            .children(chosen.then(|| icon_colored("check", accent).size(self.px(14.))))
    }

    /// What is seen under the mouse.
    pub fn hint(self, name: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
        hint::label(name)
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

    /// A file of the computer that is about to be sent.
    pub fn file_row(self, s: &Shell, file: &Path) -> Div {
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let side = self.px(34.);
        let small = match s.community.gallery.thumbnail(file) {
            Some(picture) => img(picture)
                .size(side)
                .rounded(self.px(7.))
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => icon_colored(compose::icon_of(file), self.accent)
                .size(self.px(20.))
                .into_any_element(),
        };
        self.row(10.)
            .px(self.px(6.))
            .py(self.px(4.))
            .rounded(self.px(10.))
            .bg(self.accent.opacity(0.1))
            .child(
                div()
                    .size(side)
                    .flex_shrink_0()
                    .overflow_hidden()
                    .rounded(self.px(7.))
                    .clip_corners()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(small),
            )
            .child(div().flex_1().min_w_0().truncate().child(name))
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

    /// The name of someone, in the letters that a member chose.
    pub fn name(self, s: &Shell, name: String, card: Option<MemberCard>) -> Div {
        let style = card.map(|card| card.style).unwrap_or_default();
        let still = s.preferences.reduce_motion;
        div().min_w_0().font_weight(FontWeight::SEMIBOLD).child(member_card::name(
            name,
            style.name,
            self.px(13.5),
            still,
        ))
    }

    /// The cartridge of a member before two lines of text, as tall as them.
    pub fn badge(self, s: &Shell, card: Option<MemberCard>, place: &str) -> Option<Stateful<Div>> {
        s.member_badge(card, place, (BADGE * self.scale).round())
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
