//! "How to use": one dialog over the Hub with the way from choosing an add-on to using it in a
//! game. The surface is the one of the welcome tour, which is what opens it the first time.
mod scenes;

use super::*;
use crate::{
    screens::titlebar,
    widgets::{
        dialog::modern::{Controls, Look},
        typography::spaced,
    },
};
use std::time::Duration;

const REVEAL: Duration = Duration::from_millis(300);

pub(crate) struct State {
    open: bool,
    /// It has just closed, so the focus returns to the control that opens it.
    closed: bool,
    controls: Controls,
    focus: FocusHandle,
    scroll: ScrollHandle,
}

impl State {
    pub fn new(cx: &mut Context<Shell>) -> Self {
        Self {
            open: false,
            closed: false,
            controls: Controls::default(),
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn show(&mut self) {
        self.open = true;
        self.scroll.set_offset(point(px(0.), px(0.)));
    }

    pub fn hide(&mut self) {
        self.closed |= std::mem::take(&mut self.open);
    }
}

/// How the guide adapts to the window.
#[derive(Clone, Copy)]
struct Fit {
    compact: bool,
    short: bool,
    /// The steps go one below the other.
    stacked: bool,
}

impl Fit {
    fn pick<T>(self, regular: T, short: T) -> T {
        if self.short { short } else { regular }
    }
}

impl Shell {
    pub(crate) fn hub_guide_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let closed = std::mem::take(&mut self.hub.guide.closed);
        if self.route != Route::AddonHub {
            return None;
        }
        if closed && let Some(help) = self.hub.focus.get("hub-help") {
            help.focus(window);
        }
        if !self.hub.guide.open {
            return None;
        }
        let covered = self.welcome.read(cx).is_open()
            || self.appimage.read(cx).has_dialog()
            || self.chrome_ui.modal.is_some()
            || self.chrome_ui.popup.is_some()
            || self.drop_import.is_some();
        if !covered && !self.hub.guide.focus.contains_focused(window, cx) {
            self.hub.guide.focus.focus(window);
        }
        let look = Look::of(px(titlebar::HEIGHT), cx);
        let width = (f32::from(window.viewport_size().width) - 40.).min(860.);
        let fit = Fit {
            compact: width < 800.,
            short: window.viewport_size().height <= px(700.),
            stacked: width < 700.,
        };
        self.hub.guide.controls.begin();
        let header = self.hub_guide_header(look, window, cx);
        let body = self.hub_guide_body(look, fit, cx);
        let footer = self.hub_guide_footer(look, window, cx);
        let dialog = look
            .dialog("hub-guide", px(width), window)
            .track_focus(&self.hub.guide.focus)
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" if s.hub_idle(cx) => s.hub.guide.hide(),
                    "escape" => {}
                    "tab" => {
                        let backwards = event.keystroke.modifiers.shift;
                        s.hub.guide.controls.cycle(backwards, window, cx);
                    }
                    _ => return,
                }
                cx.notify();
                cx.stop_propagation();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    s.hub.guide.controls.hide_focus();
                    cx.notify();
                }),
            )
            .child(header)
            .child(body)
            // Out of the part that scrolls, next to the button that failed.
            .children(self.hub.error.clone().map(|error| {
                look.error(error)
                    .debug_selector(|| "hub-guide-error".into())
                    .flex_shrink_0()
                    .px(px(24.))
                    .pb(px(12.))
            }))
            .child(footer);
        Some(look.overlay("hub-guide-overlay", dialog, cx).into_any_element())
    }

    fn hub_guide_header(&self, look: Look, window: &Window, cx: &mut Context<Self>) -> Div {
        look.header()
            .child(
                div()
                    .size(px(34.))
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(look.accent.opacity(0.3))
                    .bg(look.accent.opacity(0.14))
                    .child(icon(cx, "addonStore").text_color(look.accent)),
            )
            .child(
                look.text(17., 1.3)
                    .font_weight(FontWeight::BOLD)
                    .child(self.ht("store")),
            )
            .child(
                look.text(12.48, 1.4)
                    .px(px(9.))
                    .py(px(5.))
                    .rounded_full()
                    .border_1()
                    .border_color(look.line)
                    .text_color(look.muted)
                    .child(self.ht("guide_help")),
            )
            .child(div().flex_1())
            .child(
                self.hub.guide.controls.add(
                    "hub-guide-close",
                    div()
                        .id("hub-guide-close")
                        .size(px(30.))
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .hover(look.button_hover())
                        .child(icon(cx, "close").size(px(14.)).text_color(look.text)),
                    15.,
                    self.hub_idle(cx),
                    window,
                    cx,
                    |s, _, cx| {
                        s.hub.guide.hide();
                        cx.notify();
                    },
                ),
            )
    }

    fn hub_guide_body(&self, look: Look, fit: Fit, cx: &App) -> Stateful<Div> {
        let title = if fit.compact || fit.short { 24. } else { 26. };
        let content = div()
            .relative()
            .px(px(if fit.compact { 24. } else { 28. }))
            .pt(px(fit.pick(22., 18.)))
            .pb(px(fit.pick(18., 16.)))
            .child(
                look.text(10., 1.5)
                    .font_weight(FontWeight::BOLD)
                    .text_color(look.accent)
                    .child(spaced(&self.ht("guide_eyebrow"), 1.2 * look.scale)),
            )
            .child(
                look.text(title, 1.15)
                    .mt(px(8.))
                    .mb(px(6.))
                    .font_weight(FontWeight::BOLD)
                    .child(self.ht("guide_title")),
            )
            .child(
                look.text(13., 1.55)
                    .when(!fit.short, |d| d.max_w(look.px(600.)))
                    .text_color(look.muted)
                    .child(self.ht("guide_intro")),
            )
            .child(self.hub_guide_trail(look, fit, cx).mt(px(fit.pick(18., 16.))))
            .child(self.hub_guide_notes(look, fit, cx).mt(px(fit.pick(16., 14.))));
        div()
            .id("hub-guide-body")
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.hub.guide.scroll)
            .child(if palette(cx).performance {
                content.into_any_element()
            } else {
                content
                    .with_animation(
                        "hub-guide-reveal",
                        Animation::new(REVEAL).with_easing(ease_out_quint()),
                        |content, shown| content.opacity(shown).top(px(6. * (1. - shown))),
                    )
                    .into_any_element()
            })
    }

    fn hub_guide_notes(&self, look: Look, fit: Fit, cx: &App) -> Div {
        let note = |mark, key| {
            look.text(11.5, 1.5)
                .when(!fit.stacked, |d| d.flex_1())
                .min_w_0()
                .px(px(13.))
                .py(px(10.))
                .flex()
                .items_start()
                .gap(px(9.))
                .text_color(look.muted)
                .child(
                    icon(cx, mark)
                        .mt(px(1.))
                        .size(px(15.))
                        .flex_shrink_0()
                        .text_color(look.accent),
                )
                .child(div().flex_1().min_w_0().child(self.ht(key)))
        };
        let optional = note("addonStore", "guide_note_optional").border_color(look.line);
        div()
            .flex()
            .when(fit.stacked, |d| d.flex_col())
            .rounded(px(14.))
            .border_1()
            .border_color(look.line)
            .bg(look.card)
            .debug_selector(|| "hub-guide-notes".into())
            .child(note("hub-info", "guide_note_games"))
            .child(if fit.stacked { optional.border_t_1() } else { optional.border_l_1() })
    }

    /// The first time, leaving is also an answer: keep the library only, or explore the add-ons.
    fn hub_guide_footer(&self, look: Look, window: &Window, cx: &mut Context<Self>) -> Div {
        let idle = self.hub_idle(cx);
        let first = !self.hub.chose_addons();
        let skip = first.then(|| {
            self.hub.guide.controls.add(
                "hub-guide-skip",
                look.text(12., 1.5)
                    .id("hub-guide-skip")
                    .px(px(8.))
                    .py(px(6.))
                    .rounded(px(7.))
                    .border_1()
                    .border_color(transparent_black())
                    .text_color(look.muted)
                    .when(idle, |d| {
                        d.hover(|d| {
                            d.bg(look.accent.opacity(0.12))
                                .border_color(look.accent.opacity(0.3))
                                .text_color(look.accent_light)
                        })
                    })
                    .child(self.ht("guide_later")),
                7.,
                idle,
                window,
                cx,
                |s, _, cx| s.hub_action(Action::Complete(false), cx),
            )
        });
        let tones = palette(cx).tones;
        let fill = Hsla::from(rgb(tones.button));
        let ink = rgb(tones.foreground);
        let open = self.hub.guide.controls.add(
            "hub-guide-open",
            look.button("hub-guide-open", true)
                .px(px(16.))
                .bg(fill)
                .border_color(fill)
                .text_color(ink)
                .shadow(vec![BoxShadow {
                    color: look.accent.opacity(0.28),
                    offset: point(px(0.), px(8.)),
                    blur_radius: px(22.),
                    spread_radius: px(0.),
                }])
                .when(idle, |d| d.hover(move |d| d.bg(fill.opacity(0.88))))
                .child(self.ht(if first { "guide_explore" } else { "guide_done" }))
                .when(first, |d| {
                    d.child(icon(cx, "hub-right").size(px(14.)).text_color(ink))
                }),
            11.,
            idle,
            window,
            cx,
            move |s, _, cx| {
                if first {
                    s.hub_action(Action::Complete(true), cx);
                } else {
                    s.hub.guide.hide();
                    cx.notify();
                }
            },
        );
        look.footer()
            .children(skip)
            .child(div().flex_1())
            .child(open)
    }
}

#[cfg(test)]
mod tests {
    use crate::i18n::Translations;

    #[core::prelude::v1::test]
    fn every_text_exists_in_both_languages() {
        for language in ["pt-BR", "en"] {
            let i18n = Translations::new(language);
            for key in [
                "guide_help",
                "guide_eyebrow",
                "guide_title",
                "guide_intro",
                "guide_step_choose_title",
                "guide_step_choose",
                "guide_step_setup_title",
                "guide_step_setup",
                "guide_step_use_title",
                "guide_step_use",
                "guide_game_details",
                "guide_note_games",
                "guide_note_optional",
                "guide_later",
                "guide_explore",
                "guide_done",
            ] {
                // A missing text shows its key.
                assert_ne!(i18n.section("addons", key), key, "{language}");
            }
        }
    }
}
