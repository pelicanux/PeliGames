//! The achievements: what counts for them, the notice of a new one and the room of the trophies.
mod art;
mod drawings;
mod notice;
mod room;
#[cfg(all(test, feature = "ui-tests"))]
mod tests;

pub(crate) use notice::Stage;

use crate::{
    navigation::{NavDestination, Route},
    state::Shell,
    widgets::scrollbar::ScrollbarState,
};
use gpui::*;
use peligames_desktop::{
    achievements::{Achievement, Category, Day, Deed, Record},
    connections::Service,
};
use std::{collections::VecDeque, path::Path, time::Duration};

/// How often it is looked at what changes without anybody pressing something.
const LOOK: Duration = Duration::from_secs(60);
/// ↑ ↑ ↓ ↓ ← → ← → B A
const CODE: [&str; 10] = ["up", "up", "down", "down", "left", "right", "left", "right", "b", "a"];

pub(crate) struct State {
    record: Record,
    /// Nothing counts before the launcher is ready.
    counting: bool,
    waiting: VecDeque<notice::Award>,
    shown: Option<notice::Shown>,
    /// The part of the room that is open, or all of it.
    category: Option<Category>,
    scroll: ScrollbarState,
    /// How much of the code of the old games was typed.
    code: usize,
    clock: Option<Task<()>>,
}

impl State {
    pub fn read(root: &Path) -> Result<Self, String> {
        Record::read(root).map(|record| Self { record, ..Self::default() })
    }
}

impl Default for State {
    fn default() -> Self {
        Self {
            record: Record::default(),
            counting: false,
            waiting: VecDeque::new(),
            shown: None,
            category: None,
            scroll: ScrollbarState::new(),
            code: 0,
            clock: None,
        }
    }
}

impl Shell {
    /// Counts from now on. The launcher was opened, and what the person already has is worth it.
    pub(crate) fn begin_achievements(&mut self, cx: &mut Context<Self>) {
        self.trophies.counting = true;
        self.achieve(Deed::OpenLauncher, cx);
        self.trophies.clock = Some(cx.spawn(async move |this, cx| {
            while this.update(cx, Self::review_achievements).is_ok() {
                cx.background_executor().timer(LOOK).await;
            }
        }));
    }

    /// Counts what there is now: the day, the library, the add-ons and the accounts.
    pub(crate) fn review_achievements(&mut self, cx: &mut Context<Self>) {
        let minutes: u64 = self.games.iter().map(|game| game.minutes).sum();
        let addons = self.hub.overview.as_ref().map_or(0, |overview| {
            overview.state.addons.values().filter(|addon| addon.selected.is_some()).count()
        });
        let connected = |service: Service| self.connections.cards[service.index()].connected;
        let amounts = [
            (Deed::GamesInLibrary, self.games.len() as u64),
            (Deed::HoursPlayed, minutes / 60),
            (Deed::Addons, addons as u64),
            (Deed::EnterMatrix, connected(Service::Matrix).into()),
            (Deed::LinkDiscord, connected(Service::Discord).into()),
        ];
        self.count_deeds(
            |record| {
                let mut won = record.open_on(Day::now());
                won.extend(amounts.iter().flat_map(|(deed, amount)| record.reach(*deed, *amount)));
                won
            },
            cx,
        );
    }

    /// The person did it once more.
    pub(crate) fn achieve(&mut self, deed: Deed, cx: &mut Context<Self>) {
        self.count_deeds(|record| record.add(deed), cx);
    }

    /// The person did it with `thing`, which counts only the first time.
    pub(crate) fn achieve_with(&mut self, deed: Deed, thing: &str, cx: &mut Context<Self>) {
        self.count_deeds(|record| record.add_new(deed, thing), cx);
    }

    /// A game of the library was opened.
    pub(crate) fn achieve_game(&mut self, id: &str, with_mods: bool, cx: &mut Context<Self>) {
        self.count_deeds(
            |record| {
                let mut won = record.add(Deed::PlayGame);
                won.extend(record.add_new(Deed::DifferentGame, id));
                if with_mods {
                    won.extend(record.add(Deed::PlayWithMods));
                }
                if Day::now().dawn() {
                    won.extend(record.add(Deed::PlayAtDawn));
                }
                won
            },
            cx,
        );
    }

    /// A page was opened. The library is where everybody already is.
    pub(crate) fn achieve_page(&mut self, cx: &mut Context<Self>) {
        let page = match self.route {
            Route::Install => "install".to_owned(),
            Route::AddonHub => "hub".to_owned(),
            Route::Community => "community".to_owned(),
            Route::Settings => format!("{:?}", self.settings_page).to_lowercase(),
            _ => return,
        };
        self.achieve_with(Deed::VisitPage, &page, cx);
    }

    fn count_deeds(
        &mut self,
        count: impl FnOnce(&mut Record) -> Vec<&'static Achievement>,
        cx: &mut Context<Self>,
    ) {
        if !self.trophies.counting {
            return;
        }
        let before = self.trophies.record.clone();
        let won = count(&mut self.trophies.record);
        if self.trophies.record == before {
            return;
        }
        if let Err(error) = self.trophies.record.save(self.services.root()) {
            self.message = Some(error);
        }
        self.trophies.waiting.extend(won.into_iter().map(notice::Award::of));
        cx.notify();
    }

    /// The keys of the room. They go on to whom they belong.
    pub(crate) fn trophies_key(&mut self, key: &str, cx: &mut Context<Self>) {
        if self.route != Route::Trophies {
            return;
        }
        let state = &mut self.trophies;
        state.code = match () {
            _ if CODE[state.code] == key => state.code + 1,
            // A third time up: the last two are the beginning.
            _ if key == "up" && state.code == 2 => 2,
            _ => usize::from(key == CODE[0]),
        };
        if state.code == CODE.len() {
            state.code = 0;
            self.achieve(Deed::SecretCode, cx);
        }
    }

    /// Between two pictures of the documentation.
    #[cfg(all(test, feature = "ui-tests"))]
    pub(crate) fn forget_trophy_notices(&mut self) {
        self.trophies.waiting.clear();
        self.trophies.shown = None;
    }

    fn trophies_text(&self, key: &str) -> String {
        self.i18n.section("trophies", key)
    }

    fn open_trophies(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.trophies.shown = None;
        let target = NavDestination::Page(Route::Trophies);
        if self.full_screen.read(cx).is_active() {
            self.visit_destination(target, window, cx);
        } else {
            self.activate_navigation(target, cx);
        }
    }
}
