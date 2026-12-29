//! A game pressed by the key, the button or the mouse that confirms. Let go soon it turns over;
//! held, it starts the game with the effect that the covers have in the window.
use super::{Event, FullScreen, cards::RADIUS, input::{Command, REPEAT}, metrics::Metrics};
use crate::screens::library::cover_launch::Source;
use gpui::*;
use peligames_desktop::navigation_sound::Tone;

pub(super) struct Press {
    id: SharedString,
    identity: String,
    /// A key that went up, until it is known not to be a repetition.
    release: Option<Task<()>>,
}

impl FullScreen {
    /// Confirms what is in focus or, on a game of the library, starts pressing it.
    pub(super) fn press_confirm(&mut self, cx: &mut Context<Self>) {
        if !self.press_game(cx) {
            self.run(Command::Confirm, cx);
        }
    }

    /// Returns whether a game of the library is in focus.
    pub(super) fn press_game(&mut self, cx: &mut Context<Self>) -> bool {
        if self.launching || self.covered() || self.game.is_some() || self.card().is_some() {
            return false;
        }
        let (Some(target), Some(identity)) =
            (self.library.nav.current(), self.library.focused_game())
        else {
            return false;
        };
        let source = Source {
            bounds: self.library.on_screen(target.area),
            radius: self.metrics.map_or(RADIUS, |metrics: Metrics| metrics.of(RADIUS)),
            back: None,
        };
        self.press = Some(Press { id: target.id.clone(), identity: identity.clone(), release: None });
        cx.emit(Event::Hold(identity, source));
        true
    }

    /// The key is still down: X11 said it went up and down again.
    pub(super) fn keep_pressing(&mut self) {
        if let Some(press) = &mut self.press {
            press.release = None;
        }
    }

    pub(super) fn release_key(&mut self, cx: &mut Context<Self>) {
        if let Some(press) = &mut self.press {
            press.release = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(REPEAT).await;
                let _ = this.update(cx, |s, cx| s.release_game(cx));
            }));
        }
    }

    /// Turns the game over, unless it was held long enough for the effect to begin.
    pub(super) fn release_game(&mut self, cx: &mut Context<Self>) {
        let Some(Press { id, identity, .. }) = self.press.take() else {
            return;
        };
        let held = self
            .shell
            .upgrade()
            .is_some_and(|shell| shell.read(cx).suppress_hold_click.is_some());
        cx.emit(Event::LetGo);
        if !held {
            self.turn_card(id, identity, cx);
            self.sound(Tone::Confirm, cx);
        }
        cx.notify();
    }

    pub(super) fn cancel_press(&mut self, cx: &mut Context<Self>) {
        if self.press.take().is_some() {
            cx.emit(Event::LetGo);
        }
    }

    /// Whether a cover is flying to the middle of the screen, for its game to start.
    pub(super) fn set_launching(&mut self, launching: bool, cx: &mut Context<Self>) {
        let began = !std::mem::replace(&mut self.launching, launching) && launching;
        if began && self.press.is_some() {
            self.sound(Tone::Confirm, cx);
        }
    }
}
