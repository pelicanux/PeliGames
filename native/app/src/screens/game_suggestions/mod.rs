//! Games that complete the name being typed in the form that installs or adds one.
//! `GameSuggestions` owns the search and the covers; `view` shows the list under the field.
#[cfg(all(test, feature = "ui-tests"))]
pub(crate) mod tests;
mod view;

use crate::{state::Shell, widgets::input::TextInput};
use gpui::{AppContext, Bounds, Context, Entity, EventEmitter, Pixels, Task};
use peligames_desktop::{
    DesktopServices,
    installation::{DraftArtwork, GameSuggestion},
};
use std::{cell::Cell, collections::HashMap, rc::Rc, sync::Arc, time::Duration};

/// The search waits until the person stops typing.
const PAUSE: Duration = Duration::from_millis(350);
const SHORTEST: usize = 2;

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

#[derive(Default)]
enum Found {
    #[default]
    Nothing,
    Searching,
    Games(Vec<GameSuggestion>),
    Failed,
}

/// The person chose a game. Its cover is there when it had already arrived.
pub(crate) struct Chosen {
    title: String,
    cover: Option<(Arc<DraftArtwork>, String)>,
}

pub(crate) struct GameSuggestions {
    source: Arc<dyn Source>,
    /// The name that was searched last, or that needs no search.
    name: String,
    found: Found,
    open: bool,
    /// The game that Enter chooses.
    active: usize,
    draft: Option<Arc<DraftArtwork>>,
    /// The local path of each cover that arrived, by its address.
    covers: HashMap<String, String>,
    field: Rc<Cell<Bounds<Pixels>>>,
    search: Option<Task<()>>,
    loads: Vec<Task<()>>,
}

impl EventEmitter<Chosen> for GameSuggestions {}

impl GameSuggestions {
    fn new(source: Arc<dyn Source>) -> Self {
        Self {
            source,
            name: String::new(),
            found: Found::Nothing,
            open: false,
            active: 0,
            draft: None,
            covers: HashMap::new(),
            field: Default::default(),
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
        let source = self.source.clone();
        let name = name.to_owned();
        self.search = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            let _ = this.update(cx, |state, cx| {
                // The games of the previous letters stay until the new ones arrive.
                if state.games().is_empty() {
                    state.found = Found::Searching;
                }
                state.open = true;
                cx.notify();
            });
            let typed = name.clone();
            let found = cx.background_executor().spawn(async move { source.search(&typed) }).await;
            let _ = this.update(cx, |state, cx| state.arrived(&name, found, cx));
        }));
    }

    fn arrived(
        &mut self,
        name: &str,
        found: Result<Vec<GameSuggestion>, String>,
        cx: &mut Context<Self>,
    ) {
        self.active = 0;
        self.found = match found {
            Ok(games) => Found::Games(games),
            Err(_) => Found::Failed,
        };
        // Nothing to complete.
        if matches!(self.games(), [only] if only.title == name) {
            self.close(cx);
            return;
        }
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
            cx.notify();
        }
    }

    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(game) = self.games().get(index).cloned() else {
            return;
        };
        let cover = self.draft.clone().zip(self.cover(&game).cloned());
        self.name = game.title.clone();
        self.close(cx);
        cx.emit(Chosen { title: game.title, cover });
    }
}

pub(crate) fn attach(
    services: &DesktopServices,
    field: &Entity<TextInput>,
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
        cx.observe(field, |state: &mut GameSuggestions, field, cx| {
            let name = field.read(cx).content.trim().to_owned();
            state.name_changed(&name, cx);
        })
        .detach();
        GameSuggestions::new(source)
    });
    cx.observe(&state, |_, _, cx| cx.notify()).detach();
    cx.subscribe(&state, |shell, _, chosen: &Chosen, cx| {
        shell.use_suggested_game(&chosen.title, chosen.cover.clone(), cx);
    })
    .detach();
    state
}
