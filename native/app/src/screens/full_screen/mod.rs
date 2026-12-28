//! The launcher over the whole screen, used from a distance with directions, confirm and back.
//!
//! It is another presentation of the same library: games, artwork, texts and actions belong to
//! the shell, which this screen reads and asks through `Event`.
mod game;
mod hints;
mod host;
mod input;
mod layout;
mod library;
mod metrics;
mod notice;
mod options;
mod parts;
#[cfg(all(test, feature = "ui-tests"))]
mod tests;
mod window_state;

pub(crate) use host::attach;

use crate::{
    state::Shell,
    widgets::{clock::time_of_day, focus_nav::FocusNav, palette, typography},
};
use gpui::{prelude::*, *};
use game::Game;
use input::{Command, Keys};
use library::Library;
use metrics::{HEADER, MARGIN, Metrics, SMALL};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// What the mode asks the shell for. Games go by `library::model::identity`.
pub(crate) enum Event {
    Leave,
    /// Leaves the mode at the page of the game in the window.
    OpenInWindow(String),
    AddGames,
    Favorite(String),
    /// Starts the game or, when it is open, stops it.
    Play(String),
    /// The page of the game was opened and needs what is read from the disk.
    ReadMetadata(String),
}

pub(crate) struct FullScreen {
    shell: WeakEntity<Shell>,
    active: bool,
    /// The only focus of the desktop here. What is in focus inside belongs to `FocusNav`.
    focus: FocusHandle,
    return_focus: Option<FocusHandle>,
    window: window_state::WindowState,
    keys: Keys,
    library: Library,
    /// The page of a game over the library, while it is open.
    game: Option<Game>,
    /// The options over the current screen, while they are open.
    options: Option<FocusNav>,
    notice: Option<notice::Notice>,
    clock: Option<Task<()>>,
}

impl EventEmitter<Event> for FullScreen {}

impl FullScreen {
    fn new(shell: WeakEntity<Shell>, cx: &mut Context<Self>) -> Self {
        Self {
            shell,
            active: false,
            focus: cx.focus_handle(),
            return_focus: None,
            window: Default::default(),
            keys: Default::default(),
            library: Default::default(),
            game: None,
            options: None,
            notice: None,
            clock: None,
        }
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active
    }

    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active = true;
        self.game = None;
        self.options = None;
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

    fn text(&self, key: &str, cx: &App) -> String {
        self.shell.upgrade().map_or_else(String::new, |shell| {
            shell.read(cx).i18n.section("full-screen", key)
        })
    }

    /// The focus of what receives the commands now.
    fn nav(&mut self) -> &mut FocusNav {
        match (&mut self.options, &mut self.game) {
            (Some(options), _) => options,
            (None, Some(game)) => &mut game.nav,
            (None, None) => &mut self.library.nav,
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
            Command::Move(direction) => self.nav().step(direction),
            Command::Cycle { backwards } => self.nav().cycle(backwards),
            Command::Confirm => self.confirm(cx),
            Command::Back => {
                if self.options.take().is_none() && self.game.take().is_none() {
                    self.options = Some(FocusNav::default());
                }
            }
            Command::Favorite => {
                if self.options.is_none()
                    && let Some(game) = self.chosen_game()
                {
                    cx.emit(Event::Favorite(game));
                }
            }
            Command::Leave => cx.emit(Event::Leave),
        }
        cx.notify();
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.nav().current().map(|target| target.id.clone()) else {
            return;
        };
        match id.as_ref() {
            options::TO_WINDOW => self.leave_with(Event::Leave, cx),
            library::ADD_GAMES => self.leave_with(Event::AddGames, cx),
            id => {
                let Some(identity) = self.chosen_game() else {
                    return;
                };
                match id {
                    // The page already says why the button does nothing.
                    game::PLAY if self.play_hint(cx).is_none() => {}
                    game::PLAY => cx.emit(Event::Play(identity)),
                    game::FAVORITE => cx.emit(Event::Favorite(identity)),
                    game::MORE => self.leave_with(Event::OpenInWindow(identity), cx),
                    _ => self.open_game(identity, cx),
                }
            }
        }
    }

    /// The mouse went over `id`.
    fn point(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        if !self.nav().is(id) {
            self.nav().focus(id);
            // What is under the mouse is already in view; moving it would change the target.
            self.library.keep_scroll();
            cx.notify();
        }
    }

    fn press(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        self.nav().focus(id);
        self.run(Command::Confirm, cx);
    }

    fn header(&self, metrics: &Metrics, cx: &App) -> Div {
        let colors = palette(cx);
        div()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(metrics.px(HEADER))
            .px(metrics.px(MARGIN))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .font_family(typography::RETRO)
                    .text_size(metrics.px(34.))
                    .child("Peli")
                    .child(div().text_color(rgb(colors.accent)).child("Games")),
            )
            .child(
                div()
                    .text_size(metrics.px(SMALL + 4.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(colors.muted))
                    .child(time_of_day(now().as_millis() as i64)),
            )
    }

    fn hints(&self, metrics: &Metrics, cx: &App) -> Div {
        let page = self.game.as_ref().map(|game| {
            let playing = game.nav.is(game::PLAY);
            let enter = if playing { self.play_hint(cx) } else { Some("choose") };
            enter
                .map(|action| ("key_enter", action))
                .into_iter()
                .chain([("key_f", "favorite"), ("key_escape", "back"), ("key_f11", "window")])
                .collect::<Vec<_>>()
        });
        let hints: &[(&str, &str)] = if self.options.is_some() {
            &[("key_enter", "choose"), ("key_escape", "close")]
        } else if let Some(page) = &page {
            page
        } else if self.library.focused_game().is_some() {
            &[
                ("key_arrows", "move"),
                ("key_enter", "open"),
                ("key_f", "favorite"),
                ("key_escape", "options"),
                ("key_f11", "window"),
            ]
        } else {
            &[
                ("key_enter", "choose"),
                ("key_escape", "options"),
                ("key_f11", "window"),
            ]
        };
        let texts = hints
            .iter()
            .map(|(key, action)| (self.text(key, cx), self.text(action, cx)))
            .collect();
        hints::bar(texts, metrics, cx)
    }
}

fn now() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

impl Render for FullScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let metrics = Metrics::new(window.viewport_size());
        if !self.focus.is_focused(window) {
            window.focus(&self.focus);
        }
        let screen = match self.game_screen(&metrics, cx) {
            Some(game) => Some(game),
            None => self.library_screen(&metrics, window, cx),
        };
        div()
            .id("full-screen")
            .debug_selector(|| "full-screen".into())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, _, cx| s.on_key_down(event, cx)))
            .on_key_up(cx.listener(|s, event: &KeyUpEvent, _, cx| {
                let now = cx.background_executor().now();
                s.keys.released(&event.keystroke, now);
            }))
            .relative()
            .size_full()
            .text_size(metrics.px(metrics::BODY))
            .line_height(relative(1.5))
            .children(screen)
            .child(self.header(&metrics, cx))
            .child(self.hints(&metrics, cx))
            .children(self.options_layer(&metrics, cx))
            .children(self.notice.as_ref().map(|notice| notice.element(&metrics, cx)))
    }
}
