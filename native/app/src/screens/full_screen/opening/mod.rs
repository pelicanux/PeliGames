//! The short opening of the mode, over everything and with a sound of its own: shown the first
//! time the launcher comes here, or when the person asks to see one. Anything that is pressed
//! ends it, and does nothing else.
mod arcade;
mod cartridge;
mod flight;
mod pelican;
mod panel;
mod stage;
mod television;

pub(super) use panel::{Change, OPENINGS, lines, name};

use super::{Event, FullScreen, metrics::Metrics};
use crate::state::Shell;
use gpui::{prelude::*, *};
use peligames_desktop::{
    full_screen::OpeningChoice,
    opening::{self, Opening, Playing},
};
use stage::{Stage, part};
use std::time::{Duration, Instant};

/// How long the desktop has to give the whole screen before the opening starts anyway.
const PATIENCE: Duration = Duration::from_millis(600);
/// The end, in which the games appear behind it.
const LEAVING: f32 = 0.4;

pub(super) struct Openings {
    /// The launcher was not here yet.
    pub due: bool,
    shown: Option<Shown>,
}

struct Shown {
    opening: Opening,
    asked: Instant,
    /// The size that the pictures were prepared for, which takes longer than a frame.
    prepared: Option<Metrics>,
    since: Option<Instant>,
    sounds: bool,
    _sound: Option<Playing>,
}

impl Default for Openings {
    fn default() -> Self {
        // The tests that are not about it start with the games.
        Self { due: !cfg!(test), shown: None }
    }
}

impl Openings {
    pub fn is_shown(&self) -> bool {
        self.shown.is_some()
    }

    pub fn show(&mut self, opening: Opening, sounds: bool, now: Instant) {
        self.shown =
            Some(Shown { opening, asked: now, prepared: None, since: None, sounds, _sound: None });
    }
}

impl FullScreen {
    /// Ends the opening. Returns whether there was one: what ended it does nothing else.
    pub(super) fn skip_opening(&mut self, cx: &mut Context<Self>) -> bool {
        let shown = self.openings.shown.take().is_some();
        if shown {
            cx.emit(Event::OpeningEnded);
            cx.notify();
        }
        shown
    }

    pub(super) fn opening_layer(
        &mut self,
        metrics: &Metrics,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let now = cx.background_executor().now();
        let shown = self.openings.shown.as_mut()?;
        let opening = shown.opening;
        // The window changes size on the way to the whole screen, which would be seen.
        let ready = window.is_fullscreen() || now.duration_since(shown.asked) >= PATIENCE;
        let prepared = shown.prepared.replace(*metrics) == Some(*metrics);
        if ready && prepared && shown.since.is_none() {
            shown.since = Some(now);
            // A test asks for the sounds without playing them.
            shown._sound = (shown.sounds && !cfg!(test)).then(|| opening::play(opening));
        }
        let time = shown.since.map_or(0., |since| now.duration_since(since).as_secs_f32());
        let length = opening.length().as_secs_f32();
        if time >= length {
            self.skip_opening(cx);
            return None;
        }
        window.request_animation_frame();
        let stage = Stage {
            width: metrics.width,
            height: metrics.height,
            scale: metrics.scale,
            time,
            moment: opening.moment(),
        };
        let text = |key| self.text(key, cx);
        let drawing = if self.reduced {
            vec![stage.brand(0.5, part(time, 0., 0.5), 1.).into_any_element()]
        } else {
            match opening {
                Opening::Cartridge => cartridge::draw(stage, cx),
                Opening::Television => television::draw(stage, text("opening_channel")),
                Opening::Arcade => {
                    arcade::draw(stage, text("opening_credit"), text("opening_start"))
                }
                Opening::Flight => flight::draw(stage),
            }
        };
        // The arcade machine already asks for a button.
        let hint = (opening != Opening::Arcade || self.reduced).then(|| {
            div()
                .absolute()
                .bottom(metrics.px(18.))
                .w_full()
                .text_center()
                .text_size(metrics.px(super::metrics::SMALL))
                .text_color(white().opacity(0.45 * part(time, 0.2, 0.7)))
                .child(text("opening_skip"))
        });
        Some(
            div()
                .id("full-screen-opening")
                .debug_selector(|| "full-screen-opening".into())
                .occlude()
                .absolute()
                .inset_0()
                .overflow_hidden()
                .bg(rgb(0x05060d))
                .opacity(1. - part(time, length - LEAVING, length))
                .on_any_mouse_down(cx.listener(|s, _, _, cx| {
                    s.skip_opening(cx);
                    cx.stop_propagation();
                }))
                .children(drawing)
                .children(hint)
                .into_any_element(),
        )
    }
}

impl Shell {
    /// The opening of the first time here, if the person wants one.
    pub(super) fn open_full_screen(&mut self, cx: &mut Context<Self>) {
        let first =
            self.full_screen.update(cx, |screen, _| std::mem::take(&mut screen.openings.due));
        if first {
            self.show_opening(cx);
        }
    }

    pub(super) fn show_opening(&mut self, cx: &mut Context<Self>) {
        let chosen = &mut self.preferences.full_screen;
        let (sounds, surprise) = (chosen.opening_sound, chosen.opening == OpeningChoice::Surprise);
        let Some(opening) = chosen.next_opening(super::now().subsec_nanos() as usize / 1_000)
        else {
            return;
        };
        if surprise {
            self.save_preferences(cx);
        }
        let now = cx.background_executor().now();
        self.full_screen.update(cx, |screen, cx| {
            screen.openings.show(opening, sounds, now);
            cx.notify();
        });
    }
}
