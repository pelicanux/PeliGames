//! Colors, measures and controls of `pelinstall.css` (`pi-*`).
use crate::widgets::{
    facets::{self, Shade},
    icons, palette,
    theme::mix_rgb,
};
use gpui::{prelude::*, *};

pub(super) const PLAY: u32 = 0x1fd39a;
pub(super) const DANGER: u32 = 0xff6b7a;
pub(super) const WARNING: u32 = 0xf5a524;

#[derive(Clone, Copy)]
pub(super) struct Look {
    /// Interface scale; it applies to texts, not to the window chrome.
    pub scale: f32,
    pub window: Rgba,
    pub card: Rgba,
    pub card_strong: Rgba,
    pub line: Rgba,
    /// Empty part of the progress bars.
    pub track: Rgba,
    pub text: u32,
    pub muted: u32,
    pub faint: u32,
    pub error: u32,
    pub accent: u32,
    pub accent_high: u32,
    pub accent_low: u32,
    pub reduce_motion: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Plain,
    Primary,
    Danger,
    Play,
}

impl Look {
    pub fn new(cx: &App) -> Self {
        let colors = palette(cx);
        let (light, accent) = (colors.light, colors.accent);
        let pick = |on_dark: u32, on_light: u32| if light { on_light } else { on_dark };
        let card_strong = rgba(pick(0xffffff14, 0xffffffff));
        Self {
            scale: colors.text_scale,
            window: rgb(pick(0x12131c, 0xfafaff)),
            card: rgba(pick(0xffffff0b, 0x1418280a)),
            card_strong,
            line: rgba(pick(0xffffff17, 0x1418281a)),
            track: if light { rgba(0x1418281a) } else { card_strong },
            text: pick(0xf2f3f8, 0x141724),
            muted: pick(0x9a9fb3, 0x5d6378),
            faint: pick(0x6b7088, 0x8b90a3),
            error: pick(0xffb4bc, 0xb42335),
            accent,
            accent_high: mix_rgb(accent, 0xffffff, 0.3),
            accent_low: mix_rgb(accent, 0x000000, 0.22),
            reduce_motion: colors.performance,
        }
    }

    pub fn accent(&self, opacity: f32) -> Hsla {
        Hsla::from(rgb(self.accent)).opacity(opacity)
    }

    /// CSS `rem`.
    pub fn rem(&self, value: f32) -> Pixels {
        px(value * 16. * self.scale)
    }

    pub fn heading(&self, text: impl Into<SharedString>) -> Div {
        div()
            .text_size(self.rem(1.1875))
            .font_weight(FontWeight::BOLD)
            .child(text.into())
    }

    pub fn hint(&self, text: impl Into<SharedString>) -> Div {
        div()
            .mt(px(-4.))
            .text_size(self.rem(0.84375))
            .line_height(relative(1.45))
            .text_color(rgb(self.muted))
            .child(text.into())
    }

    pub fn label(&self, text: String) -> Div {
        div()
            .mb(px(-6.))
            .text_size(self.rem(0.75))
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(self.faint))
            .child(text.to_uppercase())
    }

    pub fn panel(&self) -> Div {
        div()
            .min_w_0()
            .rounded(px(14.))
            .border_1()
            .border_color(self.line)
            .bg(self.card)
    }

    /// The bordered field around a text input, with its focus ring.
    pub fn field(&self, focused: bool, input: impl IntoElement) -> Div {
        div()
            .relative()
            .flex_shrink_0()
            .h(px(44.))
            .pl(px(14.))
            .pr(px(6.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(px(13.))
            .border_1()
            .border_color(if focused {
                self.accent(0.7)
            } else {
                self.line.into()
            })
            .bg(self.card_strong)
            .when(focused, |field| {
                field.child(
                    div()
                        .absolute()
                        .inset(px(-4.))
                        .rounded(px(16.))
                        .border_3()
                        .border_color(self.accent(0.18)),
                )
            })
            .child(div().flex_1().min_w_0().child(input))
    }

    pub fn button(
        &self,
        id: &'static str,
        glyph: Option<&str>,
        label: impl Into<SharedString>,
        kind: Kind,
        disabled: bool,
    ) -> Stateful<Div> {
        let look = *self;
        let play = kind == Kind::Play;
        let filled = matches!(kind, Kind::Primary | Kind::Play);
        let radius = px(if play { 15. } else { 13. });
        let color = match kind {
            Kind::Plain => self.text,
            Kind::Danger => DANGER,
            Kind::Primary | Kind::Play => 0xffffff,
        };
        let glow = if play { PLAY } else { self.accent };
        let (high, low) = if play {
            (0x18c58e, 0x0e8f69)
        } else {
            (self.accent_high, self.accent_low)
        };
        div()
            .id(id)
            .debug_selector(move || id.into())
            .relative()
            .flex_shrink_0()
            .h(px(if play { 54. } else { 44. }))
            .px(px(18.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(if play { 10. } else { 8. }))
            .rounded(radius)
            .border_1()
            .border_color(self.line)
            .bg(self.card_strong)
            .text_color(rgb(color))
            .text_size(self.rem(if play { 1.0625 } else { 0.875 }))
            .font_weight(FontWeight::BOLD)
            .when(filled, |button| {
                button
                    .border_color(if play {
                        Hsla::from(rgb(PLAY)).opacity(0.9)
                    } else {
                        transparent_black()
                    })
                    .bg(linear_gradient(
                        120.,
                        linear_color_stop(rgb(high), 0.),
                        linear_color_stop(rgb(low), 1.),
                    ))
                    .when(!look.reduce_motion, |button| {
                        button.shadow(vec![BoxShadow {
                            color: Hsla::from(rgb(glow)).opacity(0.35),
                            offset: point(px(0.), px(10.)),
                            blur_radius: px(if play { 30. } else { 26. }),
                            spread_radius: px(0.),
                        }])
                    })
                    .child(facets::layer(
                        radius,
                        if play {
                            Shade {
                                center: 0.35,
                                edge: 0.15,
                            }
                        } else {
                            Shade {
                                center: 0.25,
                                edge: 0.08,
                            }
                        },
                    ))
                    .child(gloss(radius))
            })
            .children(glyph.map(|glyph| {
                icons::icon_colored(glyph, rgb(color))
                    .relative()
                    .flex_shrink_0()
                    .size(px(if play { 20. } else { 17. }))
            }))
            .child(div().relative().child(label.into()))
            .map(|button| self.control(button, disabled, if play { 0.55 } else { 0.5 }))
            .when(!disabled && !play, |button| {
                button.hover(move |button| button.border_color(look.accent(0.6)))
            })
    }

    /// Keyboard access and disabled state shared by every control.
    pub fn control(&self, control: Stateful<Div>, disabled: bool, opacity: f32) -> Stateful<Div> {
        let focus = self.accent(1.);
        if disabled {
            control.opacity(opacity).cursor_not_allowed()
        } else {
            control
                .focusable()
                .tab_index(0)
                .cursor_pointer()
                .focus(move |control| control.border_color(focus))
        }
    }

    /// One choice of a list: radio, name, detail and an optional tag.
    pub fn option(&self, id: ElementId, choice: Choice, disabled: bool) -> Stateful<Div> {
        let Choice {
            name,
            detail,
            tag,
            selected,
            compact,
        } = choice;
        self.control(div().id(id), disabled, 0.55)
            .flex_shrink_0()
            .min_w_0()
            .px(px(if compact { 12. } else { 14. }))
            .py(px(if compact { 8. } else { 11. }))
            .flex()
            .items_center()
            .gap(px(12.))
            .rounded(px(14.))
            .border_1()
            .border_color(if selected {
                self.accent(1.)
            } else {
                self.line.into()
            })
            .bg(if selected {
                self.accent(0.12)
            } else {
                self.card.into()
            })
            .child(
                div()
                    .size(px(18.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_2()
                    .border_color(rgb(if selected { self.accent } else { self.faint }))
                    .when(selected, |radio| {
                        radio.child(div().size(px(8.)).rounded_full().bg(rgb(self.accent)))
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(self.rem(0.875))
                            .font_weight(FontWeight::BOLD)
                            .child(name),
                    )
                    .child(
                        div()
                            .mt(px(2.))
                            .text_size(self.rem(0.75))
                            .text_color(rgb(self.muted))
                            .child(detail),
                    ),
            )
            .children(tag.map(|tag| {
                div()
                    .flex_shrink_0()
                    .px(px(8.))
                    .py(px(3.))
                    .rounded_full()
                    .bg(Hsla::from(rgb(PLAY)).opacity(0.14))
                    .text_color(rgb(PLAY))
                    .text_size(self.rem(0.6875))
                    .font_weight(FontWeight::BOLD)
                    .child(tag)
            }))
    }
}

pub(super) struct Choice {
    pub name: String,
    pub detail: String,
    pub tag: Option<String>,
    pub selected: bool,
    pub compact: bool,
}

/// Light along the top edge of a filled surface.
pub(super) fn gloss(radius: Pixels) -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(radius)
        .rounded_t(radius)
        .border_t_1()
        .border_color(rgba(0xffffff40))
}
