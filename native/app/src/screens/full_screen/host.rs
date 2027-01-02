//! What the shell does for the full-screen mode: when it covers the window and what it asks for.
use super::{
    Event, FullScreen,
    metrics::{HINTS, Metrics},
    pad,
};
use crate::{
    screens::{
        library::{cover_launch::Source, launch_message::Stage, model},
        trophies,
    },
    state::Shell,
    widgets::{palette, typography},
};
use gpui::{prelude::*, *};
use peligames_desktop::{achievements::Deed, full_screen::Background, navigation_sound};

pub(crate) fn attach(window: &mut Window, cx: &mut Context<Shell>) -> Entity<FullScreen> {
    let shell = cx.weak_entity();
    let (controller, reports) = pad::Pad::new();
    let screen = cx.new(|cx| FullScreen::new(shell, controller, cx));
    pad::attach(&screen, reports, window, cx);
    cx.subscribe_in(&screen, window, |shell, _, event, window, cx| {
        shell.answer_full_screen(event, window, cx)
    })
    .detach();
    // F11 works in the whole window. The elements only receive keys when one of them has focus,
    // which is not so when the launcher opens.
    let (shell, launcher) = (cx.weak_entity(), window.window_handle());
    cx.intercept_keystrokes(move |event, window, cx| {
        let stroke = &event.keystroke;
        if window.window_handle() != launcher {
            return;
        }
        let _ = shell.update(cx, |shell, cx| {
            shell.full_screen.update(cx, |screen, cx| screen.key_used(cx));
            if shell.key_over_opening(stroke, cx) {
                return;
            }
            if stroke.key == "f11" && !stroke.modifiers.modified() {
                shell.full_screen_key(window, cx);
            } else {
                shell.keep_visit_focus(stroke, window, cx);
            }
        });
    })
    .detach();
    screen
}

impl Shell {
    pub(crate) fn toggle_full_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hints.close();
        let picture = self.services.kept_picture(peligames_desktop::kept_picture::Place::FullScreen);
        self.full_screen.update(cx, |screen, cx| {
            screen.picture = picture;
            if screen.is_active() {
                screen.leave(window, cx);
            } else {
                screen.enter(window, cx);
            }
        });
        if self.full_screen.read(cx).is_active() {
            self.open_full_screen(cx);
            self.reward_full_screen(cx);
        }
        self.clear_cover();
        cx.notify();
    }

    /// The trophy waits for the opening, which has a sound too.
    fn reward_full_screen(&mut self, cx: &mut Context<Self>) {
        let screen = self.full_screen.read(cx);
        if screen.is_active() && !screen.openings.is_shown() {
            self.achieve(Deed::FullScreen, cx);
        }
    }

    pub(crate) fn enter_full_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.full_screen.read(cx).is_active() {
            self.toggle_full_screen(window, cx);
        }
    }

    /// F11 in the window enters the mode, which then receives the keys and leaves by itself. In a
    /// visit the keys belong to the window again.
    fn full_screen_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let toggles = self.full_screen.update(cx, |screen, _| {
            let held = screen.keys.holds_toggle(now);
            (!screen.active || screen.visiting) && !held
        });
        if toggles {
            self.toggle_full_screen(window, cx);
            cx.stop_propagation();
        }
    }

    /// Any key ends the opening. The F11 that came here may still be down, and repeats.
    fn key_over_opening(&mut self, stroke: &Keystroke, cx: &mut Context<Self>) -> bool {
        let now = cx.background_executor().now();
        let taken = self.full_screen.update(cx, |screen, cx| {
            screen.openings.is_shown()
                && ((stroke.key == "f11" && screen.keys.holds_toggle(now)) || screen.skip_opening(cx))
        });
        if taken {
            cx.stop_propagation();
        }
        taken
    }

    fn answer_full_screen(&mut self, event: &Event, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            Event::Leave => self.toggle_full_screen(window, cx),
            Event::Quit => {
                if self.may_close(cx) {
                    window.remove_window();
                }
            }
            Event::Favorite(game) => {
                if let Some(index) = self.game_index(game) {
                    self.library_favorite(index, cx);
                }
            }
            Event::Launch(game, source) => {
                if let Some(index) = self.game_index(game) {
                    self.launch_from(self.games[index].clone(), source.clone(), cx);
                }
            }
            Event::Mods(game) => {
                if let Some(index) = self.game_index(game) {
                    self.press_cover_mods(index, cx);
                }
            }
            Event::CancelLaunch => {
                self.cancel_launch_teleport(cx);
            }
            Event::Hold(game, Source { bounds, radius, .. }) => {
                if let Some(index) = self.game_index(game) {
                    self.hold_cover(index, bounds.center(), *bounds, *radius, cx);
                }
            }
            Event::LetGo => {
                self.cancel_cover_hold(cx);
                self.suppress_hold_click = None;
            }
            Event::ReadMetadata(game) => self.read_full_screen_game(game, cx),
            Event::Go(target) => self.visit_destination(*target, window, cx),
            Event::Return => self.leave_visit(window, cx),
            Event::OpenGame(game) => self.visit_game(game, cx, Self::library_open),
            Event::Community(ask) => self.answer_community(ask.clone(), cx),
            Event::Dress(change) => self.dress_full_screen(*change, window, cx),
            Event::Join => self.activate_navigation(crate::navigation::Route::Membership.into(), cx),
            Event::Arrange(change) => {
                change.apply(&mut self.preferences.full_screen);
                self.save_preferences(cx);
            }
            // A test asks for the sounds without playing them.
            Event::Sound(_) if cfg!(test) => {}
            Event::Sound(tone) => navigation_sound::play(*tone),
            Event::Type(stroke) => {
                let stroke = stroke.clone();
                pad::send(&self.full_screen, window, cx, move |window, cx| {
                    if stroke.key_char.is_some() {
                        window.dispatch_keystroke(stroke, cx);
                    } else {
                        // The other way would also write what the key is called: Enter, a new line.
                        let keystroke = stroke.clone();
                        let down = KeyDownEvent { keystroke, is_held: false };
                        window.dispatch_event(PlatformInput::KeyDown(down), cx);
                        let up = KeyUpEvent { keystroke: stroke };
                        window.dispatch_event(PlatformInput::KeyUp(up), cx);
                    }
                });
            }
            Event::ToggleSounds => {
                self.preferences.navigation_sounds = !self.preferences.navigation_sounds;
                self.save_preferences(cx);
            }
            Event::ToggleLetters => {
                let chosen = &mut self.preferences.full_screen;
                chosen.letters = !chosen.letters;
                self.save_preferences(cx);
            }
            Event::ToggleAtStart => self.toggle_full_screen_at_start(cx),
            Event::ToggleButtonStyle => {
                self.preferences.button_style = self.preferences.button_style.other();
                self.save_preferences(cx);
            }
            Event::Opening(change) => self.change_opening(*change, cx),
            Event::OpeningEnded => self.reward_full_screen(cx),
            Event::Say(message) => self.push_notice("info", None, message.clone(), None, cx),
            Event::ControllerFailed(error) => {
                let source = self.i18n.section("full-screen", "controller");
                self.push_notice("error", Some(&source), error.clone(), None, cx);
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
        self.games.iter().position(|game| model::identity(game) == identity)
    }

    /// The whole window while the mode is on, except in a visit. The layers of the window are not
    /// drawn then and keep their state for when it comes back.
    pub(crate) fn full_screen_root(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.full_screen.update(cx, |screen, _| screen.window.settle(window));
        self.settle_controller(window, cx);
        if !self.full_screen.read(cx).is_active() {
            return None;
        }
        let (sounds, reduced) =
            (self.preferences.navigation_sounds, self.preferences.reduce_motion);
        let launching = self.launch_teleport.is_some();
        self.full_screen.update(cx, |screen, cx| {
            (screen.sounds, screen.reduced) = (sounds, reduced);
            screen.set_launching(launching, cx);
        });
        self.settle_visit(cx);
        self.settle_lifted_cover(window, cx);
        if self.visiting(cx) {
            return None;
        }
        self.load_library(cx);
        let notice = self.standing_notice(cx).map(Into::into);
        self.full_screen.update(cx, |screen, _| screen.notice = notice);
        let metrics = Metrics::new(window.viewport_size());
        let stage =
            Stage { top: 0., bottom: metrics.of(HINTS), zoom: metrics.scale, text: metrics.scale };
        let trophy_stage = trophies::Stage { bottom: metrics.of(HINTS), zoom: metrics.scale };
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
                .child(match self.preferences.full_screen.background {
                    // The cover in focus is seen through, and would mix with another picture.
                    Background::Game => self.theme_backdrop(0., cx),
                    _ => self.backdrop(0., cx),
                })
                .child(self.full_screen.clone())
                .children(self.launch_teleport_layer(stage, window, cx))
                .children(self.trophy_notice(trophy_stage, window, cx))
                .children(scanlines)
                .children(reveal)
                .into_any_element(),
        )
    }
}
