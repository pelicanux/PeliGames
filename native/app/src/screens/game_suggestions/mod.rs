//! Games that complete the name being typed in the form that installs or adds one, or that match
//! its executable.
//! `GameSuggestions` owns the search and the covers; `view` shows the list under the field.
#[cfg(all(test, feature = "ui-tests"))]
pub(crate) mod tests;
mod view;

use crate::{
    state::Shell,
    widgets::{input::TextInput, scrollbar::ScrollbarState},
};
use gpui::{AppContext, Bounds, Context, Entity, EventEmitter, Pixels, Point, Task};
use peligames_desktop::{
    DesktopServices,
    installation::{DraftArtwork, GameSuggestion, game_title},
};
use std::{cell::Cell, collections::HashMap, path::Path, rc::Rc, sync::Arc, time::Duration};

/// The search waits until the person stops typing.
const PAUSE: Duration = Duration::from_millis(350);
const SHORTEST: usize = 2;
/// How many shorter names are tried when no game has the whole one.
const SHORTER: usize = 6;

/// Where the games come from. Tests never reach the network.
trait Source: Send + Sync {
    fn search(&self, typed: &str) -> Result<Vec<GameSuggestion>, String>;
    fn cover(&self, game: &GameSuggestion, draft: &DraftArtwork) -> Option<String>;
}

impl Source for DesktopServices {
    fn search(&self, typed: &str) -> Result<Vec<GameSuggestion>, String> {
        self.suggest_games(typed)
    }
    fn cover(&self, game: &GameSuggestion, draft: &DraftArtwork) -> Option<String> {
        self.suggested_cover(game, draft)
    }
}

/// The games with this name or, when there is none, the ones of its first words: what comes from
/// a file often has more than the name of the game.
fn nearest(source: &dyn Source, name: &str) -> Result<Vec<GameSuggestion>, String> {
    let games = source.search(name)?;
    if !games.is_empty() {
        return Ok(games);
    }
    let words: Vec<&str> = name.split_whitespace().collect();
    for count in (1..words.len()).rev().take(SHORTER) {
        let shorter = words[..count].join(" ");
        // An article alone brings anything.
        if shorter.chars().count() < 4 {
            break;
        }
        let games = source.search(&shorter)?;
        if !games.is_empty() {
            return Ok(games);
        }
    }
    Ok(games)
}

#[derive(Default)]
enum Found {
    #[default]
    Nothing,
    Searching,
    Games(Vec<GameSuggestion>),
    Failed,
}

/// The form takes this name: of the chosen game or of a new executable. The cover is there when it had already arrived.
pub(crate) struct Named {
    title: String,
    cover: Option<(Arc<DraftArtwork>, String)>,
}

pub(crate) struct GameSuggestions {
    source: Arc<dyn Source>,
    /// The name in the field.
    name: String,
    /// The name that the launcher put there. A typed one is never replaced.
    given: String,
    executable: String,
    /// The title that the executable suggests.
    guess: String,
    found: Found,
    open: bool,
    /// The game that Enter chooses.
    active: usize,
    draft: Option<Arc<DraftArtwork>>,
    /// The local path of each cover that arrived, by its address.
    covers: HashMap<String, String>,
    field: Rc<Cell<Bounds<Pixels>>>,
    scroll: ScrollbarState,
    check: Option<Task<()>>,
    search: Option<Task<()>>,
    loads: Vec<Task<()>>,
}

impl EventEmitter<Named> for GameSuggestions {}

impl GameSuggestions {
    fn new(source: Arc<dyn Source>) -> Self {
        Self {
            source,
            name: String::new(),
            given: String::new(),
            executable: String::new(),
            guess: String::new(),
            found: Found::Nothing,
            open: false,
            active: 0,
            draft: None,
            covers: HashMap::new(),
            field: Default::default(),
            scroll: ScrollbarState::always_visible(),
            check: None,
            search: None,
            loads: Vec::new(),
        }
    }

    fn games(&self) -> &[GameSuggestion] {
        match &self.found {
            Found::Games(games) => games,
            _ => &[],
        }
    }

    fn cover(&self, game: &GameSuggestion) -> Option<&String> {
        self.covers.get(game.cover.as_ref()?)
    }

    fn name_changed(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.name == name {
            return;
        }
        self.name = name.into();
        self.search = None;
        if name.chars().count() < SHORTEST {
            self.close(cx);
            if name.is_empty() {
                // The form was cleared: the pictures of this draft go with it.
                self.draft = None;
                self.covers.clear();
            }
            return;
        }
        self.search(name.to_owned(), true, cx);
    }

    /// Suggests the games again when the executable is another one.
    fn executable_changed(&mut self, path: &str, cx: &mut Context<Self>) {
        if self.executable == path {
            return;
        }
        self.know_executable(path, String::new());
        self.check = None;
        if path.is_empty() {
            return;
        }
        let path = path.to_owned();
        self.check = Some(cx.spawn(async move |this, cx| {
            let title = cx.background_executor().spawn(async move {
                let path = Path::new(&path);
                // A path still being typed is of no file.
                path.is_file()
                    .then(|| game_title::from_path(path, game_title::is_installer(path)))
            });
            let Some(title) = title.await.filter(|title| title.chars().count() >= SHORTEST) else {
                return;
            };
            let _ = this.update(cx, |state, cx| state.guessed(title, cx));
        }));
    }

    /// An executable that comes with its name asks for no other.
    pub(crate) fn know_executable(&mut self, path: &str, guess: String) {
        self.executable = path.into();
        if !guess.is_empty() {
            self.given = guess.clone();
            self.guess = guess;
        }
    }

    fn guessed(&mut self, title: String, cx: &mut Context<Self>) {
        let other = self.guess != title;
        self.guess = title.clone();
        let typed = !self.name.is_empty() && self.name != self.given;
        if self.name.is_empty() || (other && !typed) {
            self.name = title.clone();
            self.given = title.clone();
            cx.emit(Named { title: title.clone(), cover: None });
        }
        self.search(title, false, cx);
    }

    /// Offers the games of the name that is already in the field.
    pub(crate) fn offer(&mut self, cx: &mut Context<Self>) {
        if !self.open && self.name.chars().count() >= SHORTEST {
            self.search(self.name.clone(), false, cx);
        }
    }

    fn search(&mut self, term: String, typing: bool, cx: &mut Context<Self>) {
        let source = self.source.clone();
        self.search = Some(cx.spawn(async move |this, cx| {
            if typing {
                cx.background_executor().timer(PAUSE).await;
                let _ = this.update(cx, |state, cx| {
                    // The games of the previous letters stay until the new ones arrive.
                    if state.games().is_empty() {
                        state.found = Found::Searching;
                    }
                    state.open = true;
                    cx.notify();
                });
            }
            let found = cx.background_executor().spawn(async move { nearest(&*source, &term) }).await;
            let _ = this.update(cx, |state, cx| state.arrived(found, typing, cx));
        }));
    }

    fn arrived(
        &mut self,
        found: Result<Vec<GameSuggestion>, String>,
        typing: bool,
        cx: &mut Context<Self>,
    ) {
        self.active = 0;
        self.scroll.scroll.set_offset(Point::default());
        self.found = match found {
            Ok(games) => Found::Games(games),
            Err(_) => Found::Failed,
        };
        // Nothing to complete, or nothing to tell who was not typing a name.
        let complete = matches!(self.games(), [only] if only.title == self.name);
        if complete || (!typing && self.games().is_empty()) {
            self.close(cx);
            return;
        }
        self.open = true;
        self.load_covers(cx);
        cx.notify();
    }

    fn load_covers(&mut self, cx: &mut Context<Self>) {
        self.loads.clear();
        if self.draft.is_none() {
            self.draft = DraftArtwork::new().ok().map(Arc::new);
        }
        let Some(draft) = self.draft.clone() else {
            return;
        };
        let missing = self.games().iter().filter(|game| self.cover(game).is_none());
        let missing: Vec<_> = missing.filter_map(|game| Some((game.cover.clone()?, game.clone()))).collect();
        for (address, game) in missing {
            let (source, draft) = (self.source.clone(), draft.clone());
            self.loads.push(cx.spawn(async move |this, cx| {
                let cover =
                    cx.background_executor().spawn(async move { source.cover(&game, &draft) }).await;
                let _ = this.update(cx, |state, cx| {
                    state.covers.extend(cover.map(|cover| (address, cover)));
                    cx.notify();
                });
            }));
        }
    }

    /// The typed name stays, and the list only comes back when it changes.
    pub(crate) fn close(&mut self, cx: &mut Context<Self>) {
        self.search = None;
        self.loads.clear();
        self.found = Found::Nothing;
        self.open = false;
        cx.notify();
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.games().len();
        if count > 0 {
            self.active = (self.active + if forward { 1 } else { count - 1 }) % count;
            self.scroll.scroll.scroll_to_item(self.active);
            cx.notify();
        }
    }

    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(game) = self.games().get(index).cloned() else {
            return;
        };
        let cover = self.draft.clone().zip(self.cover(&game).cloned());
        self.name = game.title.clone();
        self.given = game.title.clone();
        self.close(cx);
        cx.emit(Named { title: game.title, cover });
    }
}

pub(crate) fn attach(
    services: &DesktopServices,
    name: &Entity<TextInput>,
    executable: &Entity<TextInput>,
    cx: &mut Context<Shell>,
) -> Entity<GameSuggestions> {
    #[cfg(not(all(test, feature = "ui-tests")))]
    let source = Arc::new(services.clone());
    #[cfg(all(test, feature = "ui-tests"))]
    let source = {
        let _ = services;
        Arc::new(tests::Offline)
    };
    let state = cx.new(|cx| {
        cx.observe(name, |state: &mut GameSuggestions, name, cx| {
            let name = name.read(cx).content.trim().to_owned();
            state.name_changed(&name, cx);
        })
        .detach();
        GameSuggestions::new(source)
    });
    cx.observe(&state, |_, _, cx| cx.notify()).detach();
    cx.observe(executable, |shell, executable, cx| {
        let path = executable.read(cx).content.trim().to_owned();
        shell.game_suggestions.update(cx, |state, cx| state.executable_changed(&path, cx));
    })
    .detach();
    cx.subscribe(&state, |shell, _, named: &Named, cx| {
        shell.name_installation(&named.title, named.cover.clone(), cx);
    })
    .detach();
    state
}
