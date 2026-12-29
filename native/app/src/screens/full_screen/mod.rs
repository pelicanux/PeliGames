//! The launcher over the whole screen, used from a distance with directions, confirm and back.
//!
//! It is another presentation of the same library: games, artwork, texts and actions belong to
//! the shell, which this screen reads and asks through `Event`.
mod bar;
mod cards;
mod carousel;
mod game;
mod game_actions;
mod hints;
mod host;
mod input;
mod layout;
mod library;
mod lift;
mod menu;
mod metrics;
mod motion;
mod notice;
mod options;
mod pad;
mod parts;
mod spotlight;
#[cfg(all(test, feature = "ui-tests"))]
mod tests;
mod visit;
mod window_state;

pub(crate) use host::attach;

use crate::{
    navigation::{NavDestination, Route},
    state::Shell,
    widgets::focus_nav::FocusNav,
};
use gpui::{prelude::*, *};
use game::Game;
use input::{Command, Keys};
use library::Library;
use menu::Menu;
use metrics::Metrics;
use pad::Pad;
use peligames_desktop::navigation_sound::Tone;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// What the mode asks the shell for. Games go by `library::model::identity`.
pub(crate) enum Event {
    Leave,
    /// Goes to a destination of the menu.
    Go(NavDestination),
    /// Goes back from a screen of the window to the mode.
    Return,
    /// Opens the page that the window has for the game.
    OpenGame(String),
    /// The same page, at the add-ons of the game.
    OpenAddons(String),
    Favorite(String),
    /// Starts the game or, when it is open, stops it.
    Play(String),
    /// The page of the game was opened and needs what is read from the disk.
    ReadMetadata(String),
    Sound(Tone),
    ToggleSounds,
    ToggleButtonStyle,
    /// Something the person should know, without having asked.
    Say(String),
    /// Controllers cannot be used, and why.
    ControllerFailed(String),
}

pub(crate) struct FullScreen {
    shell: WeakEntity<Shell>,
    active: bool,
    /// The only focus of the desktop here. What is in focus inside belongs to `FocusNav`.
    focus: FocusHandle,
    /// The focus of a screen of the window during a visit, when none of its controls has it.
    page_focus: FocusHandle,
    /// What had the focus in that screen before the menu came over it.
    behind: Option<FocusHandle>,
    /// A screen of the window is open from here; see `visit`.
    visiting: bool,
    /// The directions found nothing to go to in that screen, and the bar says so.
    mouse_only: bool,
    /// What had the focus there before the last direction, until the next frame answers it.
    stepped_from: Option<Option<FocusHandle>>,
    return_focus: Option<FocusHandle>,
    window: window_state::WindowState,
    keys: Keys,
    pad: Pad,
    library: Library,
    /// The page of a game over the library, while it is open.
    game: Option<Game>,
    /// The options over the current screen, while they are open.
    options: Option<FocusNav>,
    menu: Option<Menu>,
    /// Whether each move is answered with a sound, and whether nothing slides: both from the
    /// preferences of the launcher.
    sounds: bool,
    reduced: bool,
    notice: Option<notice::Notice>,
    clock: Option<Task<()>>,
}

impl EventEmitter<Event> for FullScreen {}

impl FullScreen {
    fn new(shell: WeakEntity<Shell>, pad: Pad, cx: &mut Context<Self>) -> Self {
        Self {
            shell,
            active: false,
            focus: cx.focus_handle(),
            page_focus: cx.focus_handle(),
            behind: None,
            visiting: false,
            mouse_only: false,
            stepped_from: None,
            return_focus: None,
            window: Default::default(),
            keys: Default::default(),
            pad,
            library: Default::default(),
            game: None,
            options: None,
            menu: None,
            sounds: false,
            reduced: false,
            notice: None,
            clock: None,
        }
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active
    }

    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active = true;
        self.show_library();
        self.return_focus = window.focused(cx);
        self.window.enter(window);
        window.focus(&self.focus);
        self.clock = Some(cx.spawn(async move |this, cx| {
            loop {
                let next = 60 - now().as_secs() % 60;
                cx.background_executor().timer(Duration::from_secs(next)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        }));
        cx.notify();
    }

    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active = false;
        self.clock = None;
        self.window.leave(window);
        self.menu = None;
        // The window keeps the screen of the visit, and what had the focus there.
        if std::mem::take(&mut self.visiting) && !self.focus.is_focused(window) {
            cx.notify();
            return;
        }
        match self.return_focus.take() {
            Some(focus) => window.focus(&focus),
            None => window.blur(),
        }
        cx.notify();
    }

    /// Leaves by something confirmed here. Its key is still down: what had the focus in the
    /// window would be pressed when it goes up.
    fn leave_with(&mut self, event: Event, cx: &mut Context<Self>) {
        self.return_focus = None;
        cx.emit(event);
    }

    fn show_library(&mut self) {
        self.game = None;
        self.options = None;
        self.menu = None;
    }

    /// Whether a layer is over the screen, whose targets then do not show the focus.
    fn covered(&self) -> bool {
        self.options.is_some() || self.menu.is_some()
    }

    /// Asks for the sound of what just happened.
    fn sound(&self, tone: Tone, cx: &mut Context<Self>) {
        if self.sounds {
            cx.emit(Event::Sound(tone));
        }
    }

    fn text(&self, key: &str, cx: &App) -> String {
        self.shell.upgrade().map_or_else(String::new, |shell| {
            shell.read(cx).i18n.section("full-screen", key)
        })
    }

    /// The focus of what receives the commands now.
    fn nav(&mut self) -> &mut FocusNav {
        if let Some(menu) = &mut self.menu {
            menu.nav()
        } else if let Some(options) = &mut self.options {
            options
        } else if let Some(game) = &mut self.game {
            &mut game.nav
        } else {
            &mut self.library.nav
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if Command::from_key(&event.keystroke).is_some() {
            cx.stop_propagation();
        }
        let now = cx.background_executor().now();
        if let Some(command) = self.keys.command(event, now) {
            self.run(command, cx);
        }
    }

    fn run(&mut self, command: Command, cx: &mut Context<Self>) {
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
                    && self.game.take().is_none()
                {
                    self.options = Some(FocusNav::default());
                }
                self.sound(Tone::Back, cx);
            }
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
        }
        cx.notify();
    }

    fn move_focus(&mut self, cx: &mut Context<Self>, step: impl FnOnce(&mut FocusNav)) {
        let before = self.nav().current().map(|target| target.id.clone());
        step(self.nav());
        if self.nav().current().map(|target| &target.id) != before.as_ref() {
            self.sound(Tone::Move, cx);
        }
    }

    /// Does what is in focus. Returns whether there was something to do.
    fn confirm(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.nav().current().map(|target| target.id.clone()) else {
            return false;
        };
        if self.menu.is_some() {
            return self.confirm_in_menu(&id, cx);
        }
        match id.as_ref() {
            options::SOUNDS => {
                // At once, so that turning them on is already heard.
                self.sounds = !self.sounds;
                cx.emit(Event::ToggleSounds);
            }
            options::BUTTON_STYLE => cx.emit(Event::ToggleButtonStyle),
            bar::BRAND => {
                // It has a sound of its own.
                self.toggle_menu(cx);
                return false;
            }
            library::ADD_GAMES => cx.emit(Event::Go(Route::Install.into())),
            id => {
                let Some(identity) = self.chosen_game() else {
                    return false;
                };
                match id {
                    // The page already says why the button does nothing.
                    game::PLAY if self.play_hint(cx).is_none() => return false,
                    game::PLAY => cx.emit(Event::Play(identity)),
                    game::FAVORITE => cx.emit(Event::Favorite(identity)),
                    game::ADDONS => cx.emit(Event::OpenAddons(identity)),
                    game::MORE => cx.emit(Event::OpenGame(identity)),
                    _ => self.open_game(identity, cx),
                }
            }
        }
        true
    }

    /// The mouse went over `id`.
    fn point(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        if !self.nav().is(id) {
            self.move_focus(cx, |nav| nav.focus(id));
            self.library.pointed = true;
            cx.notify();
        }
    }

    /// Where the commands arrive from the keyboard.
    fn receives_keys(&self, element: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        element
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, _, cx| s.on_key_down(event, cx)))
            .on_key_up(cx.listener(|s, event: &KeyUpEvent, _, cx| {
                let now = cx.background_executor().now();
                s.keys.released(&event.keystroke, now);
            }))
    }

    fn press(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        self.nav().focus(id);
        self.run(Command::Confirm, cx);
    }
}

fn now() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

impl Render for FullScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let metrics = Metrics::new(window.viewport_size());
        self.settle_focus(window, cx);
        if self.visiting {
            return self.visit_layer(window, cx);
        }
        let screen = match self.game_screen(&metrics, cx) {
            Some(game) => Some(game),
            None => self.library_screen(&metrics, window, cx),
        };
        let menu = self.menu_layer(px(0.), metrics.px(metrics::HINTS), &metrics, window, cx);
        let root = div().id("full-screen").debug_selector(|| "full-screen".into());
        self.receives_keys(root, cx)
            .relative()
            .size_full()
            .text_size(metrics.px(metrics::BODY))
            .line_height(relative(1.5))
            .children(screen)
            .children(menu)
            .child(self.header(&metrics, cx))
            .child(self.hints(&metrics, cx))
            .children(self.options_layer(&metrics, cx))
            .child(self.mouse_watch(cx))
            .children(self.notice.as_ref().map(|notice| notice.element(&metrics, cx)))
            .into_any_element()
    }
}
