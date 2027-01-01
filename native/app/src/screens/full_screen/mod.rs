//! The launcher over the whole screen, used from a distance with directions, confirm and back.
//!
//! It is another presentation of the same library: games, artwork, texts and actions belong to
//! the shell, which this screen reads and asks through `Event`.
mod appearance;
mod arrange;
mod bar;
mod card_back;
mod cards;
mod carousel;
mod commands;
mod community;
mod filter;
mod flip;
mod game;
mod game_actions;
mod hints;
mod hold;
mod host;
mod input;
mod layout;
mod letters;
mod library;
mod lift;
mod line;
mod menu;
mod metrics;
mod notice;
mod opening;
mod options;
mod pad;
mod page_field;
mod parts;
mod roll;
mod running;
mod search;
mod side;
mod spotlight;
#[cfg(all(test, feature = "ui-tests"))]
pub(crate) mod tests;
mod tile;
mod titles;
mod tools;
mod visit;
mod window_state;

pub(crate) use host::attach;

use crate::{
    navigation::NavDestination,
    screens::library::{cover_launch::Source, play_face::PlayMotion},
    state::Shell,
    widgets::focus_nav::FocusNav,
};
use community::Community;
use flip::Flip;
use gpui::{prelude::*, *};
use input::Keys;
use library::Library;
use menu::Menu;
use metrics::Metrics;
use pad::Pad;
use peligames_desktop::navigation_sound::Tone;
use search::Search;
use side::Side;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// What the mode asks the shell for. Games go by `library::model::identity`.
pub(crate) enum Event {
    Leave,
    /// Closes the launcher.
    Quit,
    /// Goes to a destination of the menu.
    Go(NavDestination),
    /// Goes back from a screen of the window to the mode.
    Return,
    /// Opens the page that the window has for the game.
    OpenGame(String),
    Favorite(String),
    /// Starts the game or, when it is open, stops it, bringing its cover from there to the middle of the screen.
    Launch(String, Source),
    CancelLaunch,
    /// Plays with the mods of an add-on or, while the game is open, closes it.
    Mods(String),
    /// The cover of a game is held, and starts it if it is held for long enough.
    Hold(String, Source),
    LetGo,
    /// The card of the game was turned and needs what is read from the disk.
    ReadMetadata(String),
    /// The titles of the top.
    Arrange(arrange::Change),
    Dress(appearance::Change),
    /// Opens the page where a membership is chosen.
    Join,
    Community(community::Ask),
    Sound(Tone),
    /// A key for the field of the page that has the focus.
    Type(Keystroke),
    ToggleSounds,
    ToggleLetters,
    ToggleAtStart,
    ToggleButtonStyle,
    Opening(opening::Change),
    /// The opening was seen or skipped.
    OpeningEnded,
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
    search: Search,
    community: Community,
    /// The panel on the right, while it is open.
    side: Option<Side>,
    /// The picture that the person keeps to put behind the games.
    picture: Option<std::path::PathBuf>,
    /// What was drawn last was drawn for a screen of this size.
    metrics: Option<Metrics>,
    /// The game of the library that is turned over.
    card: Option<Flip>,
    press: Option<hold::Press>,
    play: PlayMotion,
    launching: bool,
    openings: opening::Openings,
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
            search: Search::new(cx),
            community: Default::default(),
            side: None,
            picture: None,
            metrics: None,
            card: None,
            press: None,
            play: Default::default(),
            launching: false,
            openings: Default::default(),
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

    /// Whether the games are shown here, and not in the window.
    pub(crate) fn shows_library(&self) -> bool {
        self.active && !self.visiting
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
        self.skip_opening(cx);
        self.search.leave_page();
        self.window.leave(window);
        self.menu = None;
        self.cancel_press(cx);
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
        self.card = None;
        self.press = None;
        self.options = None;
        self.menu = None;
        self.side = None;
        self.stop_writing();
    }

    /// Whether a layer is over the screen, whose targets then do not show the focus.
    fn covered(&self) -> bool {
        self.options.is_some()
            || self.menu.is_some()
            || self.side.is_some()
            || self.search.letters.is_some()
    }

    /// Asks for the sound of what just happened.
    fn sound(&self, tone: Tone, cx: &mut Context<Self>) {
        if self.sounds {
            cx.emit(Event::Sound(tone));
        }
    }

    fn text(&self, key: &str, cx: &App) -> String {
        self.shell
            .upgrade()
            .map_or_else(String::new, |shell| shell.read(cx).i18n.section("full-screen", key))
    }

    /// The focus of what receives the commands now.
    fn nav(&mut self) -> &mut FocusNav {
        if let Some(menu) = &mut self.menu {
            menu.nav()
        } else if let Some(options) = &mut self.options {
            options
        } else if let Some(letters) = &mut self.search.letters {
            letters
        } else if let Some(side) = &mut self.side {
            &mut side.nav
        } else if let Some(card) = self.card.as_mut().filter(|card| card.is_open()) {
            &mut card.nav
        } else {
            &mut self.library.nav
        }
    }
}

fn now() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

impl Render for FullScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let metrics = Metrics::new(window.viewport_size());
        self.metrics = Some(metrics);
        self.settle_focus(window, cx);
        if self.visiting {
            return self.visit_layer(window, cx);
        }
        let placeholder = self.text(self.search.purpose.placeholder(), cx);
        self.search.settle(&metrics, placeholder, cx);
        let screen = self.library_screen(&metrics, window, cx);
        let menu = self.menu_layer(px(0.), metrics.px(metrics::HINTS), &metrics, window, cx);
        let side = self.side_layer(&metrics, window, cx);
        let letters = self.letters_layer(&metrics, cx);
        let root = div().id("full-screen").debug_selector(|| "full-screen".into());
        self.receives_keys(root, cx)
            .relative()
            .size_full()
            .text_size(metrics.px(metrics::BODY))
            .line_height(relative(1.5))
            .children(self.picture_layer(cx))
            .children(screen)
            // The menu is over the titles; only the name that closes it stays.
            .child(self.header(&metrics, cx))
            .children(menu)
            .children(self.brand_over_menu(&metrics, cx))
            .children(side)
            .children(letters)
            .child(self.hints(&metrics, cx))
            .children(self.options_layer(&metrics, cx))
            .child(self.mouse_watch(cx))
            .children(self.notice.as_ref().map(|notice| notice.element(&metrics, cx)))
            .children(self.opening_layer(&metrics, window, cx))
            .into_any_element()
    }
}
