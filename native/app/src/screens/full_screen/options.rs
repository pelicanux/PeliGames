//! The options of the mode, a layer over the current screen.
use super::{
    FullScreen,
    metrics::{CONTROL, Metrics, TITLE},
    pad::Glyph,
    parts::RADIUS,
};
use crate::widgets::{focus_nav::Target, palette};
use gpui::{prelude::*, *};
use peligames_desktop::gamepad::ButtonStyle;

pub(super) const SOUNDS: &str = "full-screen-sounds";
pub(super) const LETTERS: &str = "full-screen-screen-letters";
pub(super) const AT_START: &str = "full-screen-at-start";
pub(super) const BUTTON_STYLE: &str = "full-screen-button-style";
const WIDTH: f32 = 520.;
const PADDING: f32 = 32.;
const HEADING: f32 = 60.;
const GAP: f32 = 14.;
/// The line about the controller, under the options.
const STATUS: f32 = 26.;

impl FullScreen {
    pub(super) fn options_layer(
        &mut self,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let nav = self.options.as_mut()?;
        let area = |row: f32| {
            Bounds::new(
                point(metrics.px(PADDING), metrics.px(PADDING + HEADING + row * (CONTROL + GAP))),
                size(metrics.px(WIDTH - 2. * PADDING), metrics.px(CONTROL)),
            )
        };
        let rows = [
            (SOUNDS, area(0.)),
            (LETTERS, area(1.)),
            (AT_START, area(2.)),
            (BUTTON_STYLE, area(3.)),
        ];
        let target =
            |(id, area): (&'static str, _)| Target { id: id.into(), group: "options", area };
        nav.sync(rows.map(target).to_vec());
        let [sounds_focused, letters_focused, start_focused, style_focused] =
            rows.map(|(id, _)| nav.is(id));
        let sounds = self.switch_row("sounds", self.sounds, metrics, cx);
        let sounds =
            self.target(SOUNDS.into(), rows[0].1, sounds_focused, RADIUS, sounds, metrics, cx);
        let (shows_letters, at_start) = self.shell.upgrade().map_or((true, false), |shell| {
            let chosen = &shell.read(cx).preferences.full_screen;
            (chosen.letters, chosen.at_start)
        });
        let letters = self.switch_row("screen_letters", shows_letters, metrics, cx);
        let letters =
            self.target(LETTERS.into(), rows[1].1, letters_focused, RADIUS, letters, metrics, cx);
        let start = self.switch_row("at_start", at_start, metrics, cx);
        let start =
            self.target(AT_START.into(), rows[2].1, start_focused, RADIUS, start, metrics, cx);
        let style = self.style_row(metrics, cx);
        let style =
            self.target(BUTTON_STYLE.into(), rows[3].1, style_focused, RADIUS, style, metrics, cx);
        let colors = palette(cx);
        let (controller, ink) = match self.pad.recognized() {
            Some(name) => (format!("{}: {name}", self.text("controller", cx)), colors.text),
            None => (self.text("no_controller", cx), colors.muted),
        };
        let controller = div()
            .debug_selector(|| "full-screen-controller".into())
            .absolute()
            .top(rows[3].1.bottom() + metrics.px(GAP))
            .left(metrics.px(PADDING))
            .right(metrics.px(PADDING))
            .h(metrics.px(STATUS))
            .truncate()
            .text_color(rgb(ink))
            .child(controller);
        let panel = div()
            .debug_selector(|| "full-screen-options".into())
            .relative()
            .w(metrics.px(WIDTH))
            .h(rows[3].1.bottom() + metrics.px(GAP + STATUS + PADDING))
            .rounded(metrics.px(24.))
            .border_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.background))
            .child(
                div()
                    .absolute()
                    .top(metrics.px(PADDING - 8.))
                    .left(metrics.px(PADDING))
                    .text_size(metrics.px(TITLE))
                    .font_weight(FontWeight::BOLD)
                    .child(self.text("options", cx)),
            )
            .child(sounds)
            .child(letters)
            .child(start)
            .child(style)
            .child(controller);
        Some(
            div()
                .id("full-screen-options-veil")
                .occlude()
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .bottom(metrics.px(super::metrics::HINTS))
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x000000a6))
                .child(panel)
                .into_any_element(),
        )
    }

    /// The style of the buttons, with the buttons drawn in it.
    fn style_row(&self, metrics: &Metrics, cx: &App) -> Div {
        let colors = palette(cx);
        let style = self.pad.style;
        let name = match style {
            ButtonStyle::Xbox => "Xbox",
            ButtonStyle::PlayStation => "PlayStation",
        };
        let sample = [Glyph::South, Glyph::East, Glyph::North]
            .map(|glyph| glyph.element(style, rgb(colors.text), metrics));
        self.row("button_style", metrics, cx)
            .child(div().text_color(rgb(colors.muted)).child(name))
            .child(div().flex().gap(metrics.px(6.)).children(sample))
    }

    /// An option and its name; what it is now goes after.
    fn row(&self, label: &str, metrics: &Metrics, cx: &App) -> Div {
        let colors = palette(cx);
        div()
            .size_full()
            .px(metrics.px(20.))
            .flex()
            .items_center()
            .gap(metrics.px(14.))
            .rounded(metrics.px(RADIUS))
            .border_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.surface))
            .font_weight(FontWeight::SEMIBOLD)
            .child(div().flex_1().min_w_0().truncate().child(self.text(label, cx)))
    }

    /// An option that is on or off, said in words and drawn.
    fn switch_row(&self, label: &str, on: bool, metrics: &Metrics, cx: &App) -> Div {
        let colors = palette(cx);
        let state = if on { "on" } else { "off" };
        let track = if on { rgb(colors.accent) } else { rgb(colors.border) };
        self.row(label, metrics, cx)
            .child(
                div()
                    .debug_selector(move || format!("full-screen-switch-{state}"))
                    .text_color(rgb(colors.muted))
                    .child(self.text(state, cx)),
            )
            .child(
                div()
                    .w(metrics.px(48.))
                    .h(metrics.px(28.))
                    .p(metrics.px(4.))
                    .flex()
                    .when(on, |d| d.justify_end())
                    .rounded_full()
                    .bg(track)
                    .child(div().size(metrics.px(20.)).rounded_full().bg(white())),
            )
    }
}
