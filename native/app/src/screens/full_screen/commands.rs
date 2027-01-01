//! What each command does where the focus is, and how the keys and the mouse give them.
use super::{
    Event, FullScreen, bar, game, input::Command, library, opening, options, running, search::Purpose, side::Kind,
    titles, tools,
};
use crate::{navigation::Route, widgets::focus_nav::FocusNav};
use gpui::{prelude::*, *};
use peligames_desktop::navigation_sound::Tone;

impl FullScreen {
    pub(super) fn on_key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.menu.is_none() && self.letter_of_keyboard(event, cx) {
            cx.stop_propagation();
            return;
        }
        if self.search.typing && self.menu.is_none() {
            // The letters that are commands elsewhere belong to the field.
            let key = event.keystroke.key.as_str();
            let command = Command::from_key(&event.keystroke)
                .filter(|_| key.len() > 1 && !matches!(key, "space" | "backspace"));
            if self.key_while_typing(command, cx) {
                return;
            }
        }
        if Command::from_key(&event.keystroke).is_some() {
            cx.stop_propagation();
        }
        if Command::from_key(&event.keystroke) == Some(Command::Confirm) {
            self.keep_pressing();
        }
        let now = cx.background_executor().now();
        match self.keys.command(event, now) {
            Some(Command::Confirm) => self.press_confirm(cx),
            Some(command) => self.run(command, cx),
            None => {}
        }
    }

    /// A command that came from something that is pressed on the screen.
    pub(super) fn command(&mut self, command: Command, cx: &mut Context<Self>) {
        let writing = self.search.typing && self.menu.is_none();
        if !(writing && self.key_while_typing(Some(command), cx)) {
            self.run(command, cx);
        }
    }

    pub(super) fn run(&mut self, command: Command, cx: &mut Context<Self>) {
        if self.launching {
            if command == Command::Back {
                cx.emit(Event::CancelLaunch);
                self.sound(Tone::Back, cx);
            }
            return;
        }
        self.cancel_press(cx);
        match command {
            Command::Move(direction) => {
                self.library.pointer = None;
                self.move_focus(cx, |nav| nav.step(direction));
            }
            Command::Cycle { backwards } => {
                self.library.pointer = None;
                self.move_focus(cx, |nav| nav.cycle(backwards));
            }
            Command::Confirm => {
                if self.confirm(cx) {
                    self.sound(Tone::Confirm, cx);
                }
            }
            Command::Back => {
                if !self.leave_menu()
                    && self.options.take().is_none()
                    && !self.close_writing(cx)
                    && self.side.take().is_none()
                    && !self.turn_back(cx)
                {
                    if !self.search.query(cx).is_empty() {
                        self.search.clear();
                    } else if !self.leave_step(cx) {
                        self.options = Some(FocusNav::default());
                    }
                }
                self.sound(Tone::Back, cx);
            }
            Command::Title { backwards } if self.search.letters.is_some() => {
                if backwards { self.turn_case(cx) } else { self.write_space(cx) }
            }
            Command::Title { backwards } => self.turn_title(backwards, cx),
            Command::Favorite if self.search.letters.is_some() => self.erase_letter(cx),
            Command::Favorite if self.like_chosen_post(cx) => self.sound(Tone::Confirm, cx),
            Command::Favorite => {
                if !self.covered()
                    && let Some(game) = self.chosen_game()
                {
                    cx.emit(Event::Favorite(game));
                    self.sound(Tone::Confirm, cx);
                }
            }
            Command::Menu => self.toggle_menu(cx),
            Command::Leave => cx.emit(Event::Leave),
            Command::Letters => self.turn_letters(cx),
        }
        cx.notify();
    }

    pub(super) fn move_focus(&mut self, cx: &mut Context<Self>, step: impl FnOnce(&mut FocusNav)) {
        let before = self.nav().current().map(|target| target.id.clone());
        step(self.nav());
        if self.nav().current().map(|target| &target.id) != before.as_ref() {
            self.sound(Tone::Move, cx);
        }
    }

    /// Does what is in focus. Returns whether there was something to do.
    pub(super) fn confirm(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.nav().current().map(|target| target.id.clone()) else {
            return false;
        };
        if self.menu.is_some() {
            return self.confirm_in_menu(&id, cx);
        }
        if self.search.letters.is_some() {
            self.press_letter(&id, cx);
            return true;
        }
        if self.side.is_some() {
            return self.confirm_in_side(&id, cx);
        }
        if let Some(title) = titles::of_id(&id) {
            self.choose_title(title);
            return true;
        }
        if self.in_community()
            && let Some(done) = self.confirm_in_community(&id, cx)
        {
            return done;
        }
        match id.as_ref() {
            options::SOUNDS => {
                // At once, so that turning them on is already heard.
                self.sounds = !self.sounds;
                cx.emit(Event::ToggleSounds);
            }
            options::LETTERS => cx.emit(Event::ToggleLetters),
            options::AT_START => cx.emit(Event::ToggleAtStart),
            options::BUTTON_STYLE => cx.emit(Event::ToggleButtonStyle),
            opening::OPENINGS => {
                self.options = None;
                self.open_side(Kind::Opening, cx);
            }
            bar::BRAND => {
                // It has a sound of its own.
                self.toggle_menu(cx);
                return false;
            }
            running::RUNNING => return self.show_running(cx),
            bar::APPEARANCE => self.open_side(Kind::Appearance, cx),
            bar::ARRANGE => self.open_side(Kind::Arrange, cx),
            tools::FILTER => self.open_side(Kind::Filter, cx),
            tools::SEARCH => {
                let text = self.search.query(cx);
                self.begin_writing(Purpose::Games, text, cx);
            }
            library::ADD_GAMES => cx.emit(Event::Go(Route::Install.into())),
            id => {
                let Some(identity) = self.chosen_game() else {
                    return false;
                };
                match id {
                    // The page already says why the button does nothing.
                    game::PLAY if self.play_hint(cx).is_none() => return false,
                    game::PLAY => {
                        if let Some(source) = self.card_source() {
                            cx.emit(Event::Launch(identity, source));
                        }
                    }
                    game::MODS if self.mods_hint(cx).is_none() => return false,
                    game::MODS => cx.emit(Event::Mods(identity)),
                    game::DETAILS | game::MORE => cx.emit(Event::OpenGame(identity)),
                    game::FAVORITE => cx.emit(Event::Favorite(identity)),
                    id => self.turn_card(id.to_owned().into(), identity, cx),
                }
            }
        }
        true
    }

    /// The mouse went over `id`.
    pub(super) fn point(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        if !self.nav().is(id) {
            self.cancel_press(cx);
            self.move_focus(cx, |nav| nav.focus(id));
            self.library.pointed = true;
            cx.notify();
        }
    }

    /// Where the commands arrive from the keyboard.
    pub(super) fn receives_keys(
        &self,
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, _, cx| s.on_key_down(event, cx)))
            .on_key_up(cx.listener(|s, event: &KeyUpEvent, _, cx| {
                let now = cx.background_executor().now();
                s.keys.released(&event.keystroke, now);
                if Command::from_key(&event.keystroke) == Some(Command::Confirm) {
                    s.release_key(cx);
                }
            }))
    }

    /// The mouse clicked `id`.
    pub(super) fn press(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        if self.search.typing {
            self.keep_text(cx);
        }
        if !self.nav().has(id) {
            // The top stays in reach of the mouse beside a turned card and the letters. What has
            // the focus in them is not what was clicked.
            self.close_writing(cx);
            self.turn_back(cx);
            cx.notify();
            if !self.nav().has(id) {
                return;
            }
        }
        self.nav().focus(id);
        if self.press.is_some() {
            self.release_game(cx);
        } else {
            self.run(Command::Confirm, cx);
        }
    }
}
