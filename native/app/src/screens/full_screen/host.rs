//! What the shell does for the full-screen mode: when it covers the window and what it asks for.
use super::{Event, FullScreen};
use crate::{
    navigation::Route,
    screens::library::model,
    state::Shell,
    widgets::{palette, typography},
};
use gpui::{prelude::*, *};

pub(crate) fn attach(window: &mut Window, cx: &mut Context<Shell>) -> Entity<FullScreen> {
    let shell = cx.weak_entity();
    let screen = cx.new(|cx| FullScreen::new(shell, cx));
    cx.subscribe_in(&screen, window, |shell, _, event, window, cx| {
        shell.answer_full_screen(event, window, cx)
    })
    .detach();
    // F11 works in the whole window. The elements only receive keys when one of them has focus,
    // which is not so when the launcher opens.
    let (shell, launcher) = (cx.weak_entity(), window.window_handle());
    cx.intercept_keystrokes(move |event, window, cx| {
        let stroke = &event.keystroke;
        if stroke.key == "f11" && !stroke.modifiers.modified() && window.window_handle() == launcher
        {
            let _ = shell.update(cx, |shell, cx| shell.full_screen_key(window, cx));
        }
    })
    .detach();
    screen
}

impl Shell {
    pub(crate) fn toggle_full_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hints.close();
        self.full_screen.update(cx, |screen, cx| {
            if screen.is_active() {
                screen.leave(window, cx);
            } else {
                screen.enter(window, cx);
            }
        });
        cx.notify();
    }

    /// F11 in the window enters the mode, which then receives the keys and leaves by itself.
    fn full_screen_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let enters = self.full_screen.update(cx, |screen, _| {
            let held = screen.keys.holds_toggle(now);
            !screen.is_active() && !held
        });
        if enters {
            self.toggle_full_screen(window, cx);
            cx.stop_propagation();
        }
    }

    fn answer_full_screen(&mut self, event: &Event, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            Event::Leave => self.toggle_full_screen(window, cx),
            Event::Favorite(game) => {
                if let Some(index) = self.game_index(game) {
                    self.library_favorite(index, cx);
                }
            }
            Event::Play(game) => {
                if let Some(index) = self.game_index(game) {
                    self.start_game_at(index, cx);
                }
            }
            Event::ReadMetadata(game) => self.read_full_screen_game(game, cx),
            // The window would not open anything, and the mode has nowhere else to say why.
            Event::OpenInWindow(_) | Event::AddGames if self.navigation_blocked(cx) => {
                let message = self.i18n.section("full-screen", "window_busy");
                self.push_notice("info", None, message, None, cx);
            }
            Event::OpenInWindow(game) => {
                if let Some(index) = self.game_index(game) {
                    self.toggle_full_screen(window, cx);
                    self.library_open(index, cx);
                }
            }
            Event::AddGames => {
                self.toggle_full_screen(window, cx);
                self.navigate(Route::Install, cx);
            }
        }
    }

    fn read_full_screen_game(&self, identity: &str, cx: &mut Context<Self>) {
        let Some(index) = self.game_index(identity) else {
            return;
        };
        let game = self.games[index].clone();
        let (name, identity) = (game.info.name.clone(), identity.to_owned());
        let (services, sources) = (self.services.clone(), self.library_sources.clone());
        cx.spawn(async move |this, cx| {
            let metadata = cx
                .background_executor()
                .spawn(async move { services.game_metadata(&sources, &game) })
                .await;
            let _ = this.update(cx, |shell, cx| match metadata {
                Ok(metadata) => shell.full_screen.update(cx, |screen, cx| {
                    screen.set_metadata(&identity, metadata);
                    cx.notify();
                }),
                Err(error) => shell.push_notice("error", Some(&name), error, None, cx),
            });
        })
        .detach();
    }

    pub(super) fn game_index(&self, identity: &str) -> Option<usize> {
        self.games
            .iter()
            .position(|game| model::identity(game) == identity)
    }

    /// The whole window while the mode is on. The layers of the window are not drawn then and
    /// keep their state for when it comes back.
    pub(crate) fn full_screen_root(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.full_screen
            .update(cx, |screen, _| screen.window.settle(window));
        if !self.full_screen.read(cx).is_active() {
            return None;
        }
        self.load_library(cx);
        let notice = self.standing_notice(cx).map(Into::into);
        self.full_screen
            .update(cx, |screen, _| screen.notice = notice);
        let effects = self.theme_effects.read(cx);
        let (scanlines, reveal) = (effects.screen(true), effects.reveal_layer(window, cx));
        Some(
            div()
                .id("full-screen-root")
                .size_full()
                .relative()
                .bg(rgb(palette(cx).background))
                .text_color(rgb(palette(cx).text))
                .font_family(typography::BODY)
                .font_weight(FontWeight::NORMAL)
                .child(self.backdrop(0., cx))
                .child(self.full_screen.clone())
                .children(scanlines)
                .children(reveal)
                .into_any_element(),
        )
    }
}
