//! The button that add-ons give to the covers of the games that have mods, to play with them.
use super::*;
use crate::widgets::{icons::icon_colored, neon};
use peligames_desktop::cover_actions::Offer;
use peligames_scene::CoverOverlay;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

/// Between two questions while a game started this way is open.
const WATCH: Duration = Duration::from_secs(4);
/// How long a game may take to appear as open after it was started.
const OPENING: Duration = Duration::from_secs(20);

#[derive(Default)]
pub(crate) struct State {
    /// By the id of the game.
    offers: HashMap<String, Offer>,
    /// The game whose button was pressed, until its add-on answers.
    working: Option<String>,
    watch_until: Option<Instant>,
    /// What was asked for, until the add-on says that it happened.
    asked: Option<Asked>,
    /// When each game that is open was first seen so.
    since: HashMap<String, Instant>,
    /// The ones that were not counted yet for the achievements.
    opened: Vec<String>,
    reader: Option<Task<()>>,
    /// The cover whose button is under the pointer.
    pointed: Option<usize>,
}

struct Asked {
    game: String,
    stop: bool,
}

impl State {
    /// A button that disappeared does not say that the pointer left it.
    pub(super) fn leave_button(&mut self) {
        self.pointed = None;
    }

    pub(crate) fn points_at(&self, index: usize) -> bool {
        self.pointed == Some(index)
    }

    /// The add-on that has mods turned on for the game.
    pub(crate) fn addon_of(&self, game: &str) -> Option<&str> {
        self.offers.get(game).map(|offer| offer.session.id.as_str())
    }

    /// What the game is doing, as a text of `gameExecution`, when an add-on has it open.
    pub(super) fn status(&self, game: &str) -> Option<&'static str> {
        let running = self.offers.get(game).is_some_and(|offer| offer.action.running);
        let asked = self.asked.as_ref().filter(|asked| {
            let waiting = self.watch_until.is_some_and(|end| Instant::now() < end);
            asked.game == game && (self.working.is_some() || waiting)
        });
        match (running, asked.map(|asked| asked.stop)) {
            (true, Some(true)) => Some("stopping"),
            (true, _) => Some("running"),
            (false, Some(false)) => Some("loading"),
            (false, _) => None,
        }
    }

    pub(super) fn elapsed(&self, game: &str) -> Option<Duration> {
        (self.status(game) == Some("running")).then(|| self.since.get(game))?.map(Instant::elapsed)
    }

    fn receive(&mut self, offers: HashMap<String, Offer>) -> bool {
        let changed = offers.len() != self.offers.len()
            || offers.iter().any(|(id, offer)| {
                self.offers.get(id).is_none_or(|known| known.action != offer.action)
            });
        self.offers = offers;
        let running = |game: &str| self.offers.get(game).is_some_and(|it| it.action.running);
        self.since.retain(|game, _| running(game));
        for (game, _) in self.offers.iter().filter(|(_, offer)| offer.action.running) {
            if self.since.contains_key(game) {
                continue;
            }
            self.since.insert(game.clone(), Instant::now());
            self.opened.push(game.clone());
        }
        if self.asked.as_ref().is_some_and(|asked| running(&asked.game) != asked.stop) {
            self.asked = None;
        }
        changed
    }

    /// The games that were opened with mods since the last time.
    fn take_opened(&mut self) -> Vec<String> {
        std::mem::take(&mut self.opened)
    }

    fn watching(&self) -> bool {
        self.watch_until.is_some_and(|end| Instant::now() < end)
            || self.offers.values().any(|offer| offer.action.running)
    }
}

/// What the button of a game shows now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Button {
    pub label: String,
    pub running: bool,
    pub working: bool,
    pub enabled: bool,
}

impl Button {
    pub fn icon(&self) -> &'static str {
        if self.running { "library-stop" } else { "mods" }
    }
}

impl Shell {
    /// `None` when no add-on has mods turned on for the game.
    pub(crate) fn cover_mods(&self, game: &LibraryGame) -> Option<Button> {
        self.preferences.interface.cover_mods.then(|| self.mods_button(game))?
    }

    fn mods_button(&self, game: &LibraryGame) -> Option<Button> {
        let state = &self.library_runtime.mods;
        let action = &state.offers.get(game.id())?.action;
        let working = matches!(state.status(game.id()), Some("loading" | "stopping"));
        let free = !self.library_execution.is_active(game.id())
            && !self.installation_busy
            && !self.library_mutation_busy();
        Some(Button {
            label: match (working, action.running) {
                (false, _) => action.label.clone(),
                (true, false) => self.i18n.section("gameExecution", "loading"),
                (true, true) => self.i18n.section("gameExecution", "stopping"),
            },
            running: action.running,
            working,
            enabled: state.working.is_none() && !working && (action.running || free),
        })
    }

    /// Asks the add-ons again, and goes on asking while one of the games is open.
    pub(crate) fn refresh_cover_mods(&mut self, cx: &mut Context<Self>) {
        self.library_runtime.mods.reader = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok((services, language, games)) = this.update(cx, |s, _| {
                    (s.services.clone(), s.preferences.language.clone(), s.games.clone())
                }) else {
                    return;
                };
                let offers = cx
                    .background_executor()
                    .spawn(async move { services.cover_actions(&language, &games) })
                    .await;
                let watching = this.update(cx, |s, cx| {
                    let state = &mut s.library_runtime.mods;
                    // The answer of a button that was pressed meanwhile is newer than this one.
                    if state.working.is_none() && state.receive(offers) {
                        for game in state.take_opened() {
                            s.achieve_game(&game, true, cx);
                        }
                        cx.notify();
                    }
                    s.library_runtime.mods.watching()
                });
                if !watching.unwrap_or(false) {
                    return;
                }
                // The time that the game is open for is on the screen.
                for _ in 0..WATCH.as_secs() {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
            }
        }));
    }

    /// Starts the game with its mods or, while it is open, closes it.
    pub(crate) fn press_cover_mods(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(game) = self.games.get(index).cloned() {
            self.press_mods(&game, cx);
        }
    }

    pub(super) fn press_mods(&mut self, game: &LibraryGame, cx: &mut Context<Self>) {
        let game = game.clone();
        if !self.mods_button(&game).is_some_and(|button| button.enabled) {
            return;
        }
        let state = &mut self.library_runtime.mods;
        let Some(offer) = state.offers.get(game.id()).cloned() else {
            return;
        };
        state.working = Some(game.id().to_owned());
        state.asked = Some(Asked { game: game.id().to_owned(), stop: offer.action.running });
        cx.notify();
        let (services, sources) = (self.services.clone(), self.library_sources.clone());
        let (language, games) = (self.preferences.language.clone(), self.games.clone());
        cx.spawn(async move |this, cx| {
            let name = game.info.name.clone();
            let (result, offers) = cx
                .background_executor()
                .spawn(async move {
                    let result = services.run_cover_action(&offer, &language, &sources, &game);
                    (result, services.cover_actions(&language, &games))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                let state = &mut s.library_runtime.mods;
                state.working = None;
                state.receive(offers);
                match result {
                    Ok(()) => state.watch_until = Some(Instant::now() + OPENING),
                    Err(error) => {
                        state.asked = None;
                        s.push_notice("error", Some(&name), error, None, cx);
                    }
                }
                s.refresh_cover_mods(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn toggle_cover_mods(&mut self, cx: &mut Context<Self>) {
        let shown = &mut self.preferences.interface.cover_mods;
        *shown = !*shown;
        self.save_preferences(cx);
    }

    /// The button over the cover of `index`, for whoever is pointing at it. A cover that is
    /// tilted has it in its picture, `lift` from its place, and only the place to press is here.
    pub(super) fn cover_mods_button(
        &self,
        index: usize,
        pointed: bool,
        lift: Option<(f32, f32)>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let game = &self.games[index];
        let button = self.cover_mods(game)?;
        let ready = pointed && !self.library_execution.is_active(game.id());
        if !button.running && !button.working && !ready {
            return None;
        }
        let scale = self.preferences.scale;
        let [right, bottom] = if self.preferences.library_list {
            // Beside the button that plays.
            [75., 27.]
        } else {
            CoverOverlay::MODS
        };
        let (dx, dy) = lift.unwrap_or_default();
        let place = |middle: f32| (middle - SIDE * 0.5) * scale;
        let key = div()
            .id(SharedString::from(format!("library-mods-{index}")))
            .debug_selector(move || format!("library-mods-{index}"))
            .focusable()
            .absolute()
            .right(px(place(right) - dx))
            .bottom(px(place(bottom) - dy))
            .size(px(SIDE * scale))
            .tooltip(crate::widgets::hint::label(button.label.clone()))
            .when(button.enabled, |d| d.cursor_pointer())
            .when(lift.is_none(), |d| d.child(self.mods_key(&button, index, cx)))
            .on_hover(cx.listener(move |s, over, _, cx| {
                let pointed = &mut s.library_runtime.mods.pointed;
                if *over {
                    *pointed = Some(index);
                } else if *pointed == Some(index) {
                    *pointed = None;
                }
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |s, event: &ClickEvent, _, cx| {
                // The keyboard already answered when the key went down.
                if matches!(event, ClickEvent::Mouse(_)) {
                    s.press_cover_mods(index, cx);
                }
                cx.stop_propagation();
            }))
            .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, cx| {
                if ["enter", "space"].contains(&event.keystroke.key.as_str()) {
                    s.press_cover_mods(index, cx);
                    cx.stop_propagation();
                }
            }));
        Some(key.into_any_element())
    }

    /// The same drawing that `cover.wgsl` has.
    fn mods_key(&self, button: &Button, index: usize, cx: &App) -> Div {
        let scale = self.preferences.scale;
        let over = self.library_runtime.mods.points_at(index);
        let color = Hsla::from(rgb(if button.running { 0xef4444 } else { palette(cx).accent }));
        let color = color.blend(white().opacity(if over { 0.22 } else { 0. }));
        let tone = Rgba::from(color);
        let light = 0.299 * tone.r + 0.587 * tone.g + 0.114 * tone.b > 0.7;
        let ink = Hsla::from(rgb(if light { 0x0a0e18 } else { 0xffffff }));
        let radius = if neon::active(cx) { 9. } else { SIDE * 0.5 };
        div()
            .size_full()
            .rounded(px(radius * scale))
            .bg(color)
            .when(!button.enabled && !button.working, |d| d.opacity(0.5))
            .shadow(vec![BoxShadow {
                color: color.opacity(if over { 0.6 } else { 0.4 }),
                offset: point(px(0.), px(0.)),
                blur_radius: px(16. * scale),
                spread_radius: px(0.),
            }])
            .flex()
            .items_center()
            .justify_center()
            .child(if button.working {
                icons::loading_ring(cx, px(18. * scale), self.preferences.reduce_motion)
            } else {
                icon_colored(button.icon(), ink).size(px(20. * scale)).into_any_element()
            })
    }
}

/// Of the button, like the one that plays.
const SIDE: f32 = 38.;

#[cfg(test)]
pub(crate) mod tests {
    use super::Offer;
    use crate::{
        navigation::Route,
        screens::{
            appimage::tests::click,
            full_screen::tests::{Mode, games},
        },
        state::Shell,
    };
    use gpui::TestAppContext;

    pub(crate) fn offer(game: &str, label: &str, running: bool) -> Offer {
        serde_json::from_value::<peligames_addon_kit::native_ui::CoverAction>(serde_json::json!({
            "game": game, "action": "play", "label": label, "running": running
        }))
        .map(|action| Offer {
            action,
            session: peligames_addon_kit::native_ui::Session {
                id: "missing".into(),
                route: "game".into(),
                target: peligames_addon_kit::manifest::Target::GameMods,
                selection: Default::default(),
            },
        })
        .unwrap()
    }

    pub(crate) fn give(shell: &mut Shell, game: &str, running: bool) {
        let label = if running { "Parar" } else { "Com mods" };
        let state = &mut shell.library_runtime.mods;
        state.offers.insert(game.into(), offer(game, label, running));
    }

    fn point_at(mode: &mut Mode, cover: &'static str) {
        let place = mode.cx.debug_bounds(cover).unwrap().center();
        mode.cx.simulate_mouse_move(place, None, gpui::Modifiers::none());
        mode.cx.run_until_parked();
    }

    #[gpui::test]
    fn only_the_cover_with_mods_has_the_button_and_the_option_hides_it(cx: &mut TestAppContext) {
        let mut mode = Mode::window("cover-mods", games(3, 0), cx);
        mode.change(|shell, _| give(shell, "/fixture/1", false));
        assert!(!mode.shows("library-mods-1"), "only for whoever points at the cover");
        point_at(&mut mode, "library-cover-0");
        assert!(!mode.shows("library-mods-0"));
        point_at(&mut mode, "library-cover-1");
        let (button, cover) = (
            mode.cx.debug_bounds("library-mods-1").unwrap(),
            mode.cx.debug_bounds("library-cover-1").unwrap(),
        );
        assert!(cover.contains(&button.origin) && cover.contains(&button.bottom_right()));
        assert!(!button.intersects(&mode.cx.debug_bounds("library-play-1").unwrap()));

        mode.change(|shell, cx| shell.toggle_cover_mods(cx));
        assert!(!mode.shows("library-mods-1"));
        let saved = mode.shell.read_with(mode.cx, |shell, _| shell.services.preferences());
        assert!(!saved.unwrap().interface.cover_mods);
    }

    #[gpui::test]
    fn an_open_game_shows_how_to_close_it_and_a_failure_is_said(cx: &mut TestAppContext) {
        let mut mode = Mode::window("cover-mods-running", games(3, 0), cx);
        mode.change(|shell, _| give(shell, "/fixture/1", true));
        assert!(mode.shows("running-console") && !mode.shows("library-mods-1"));
        assert!(!mode.shows("library-play-1"), "only for whoever points at the cover");
        point_at(&mut mode, "library-cover-1");
        mode.cx.executor().allow_parking();
        click(mode.cx, "library-play-1");
        mode.cx.run_until_parked();
        let (route, errors) = mode.shell.read_with(mode.cx, |shell, _| {
            let notices = shell.chrome_ui.store.items.iter();
            (shell.route, notices.filter(|notice| notice.target == "error").count())
        });
        assert_eq!(errors, 1, "the add-on is not there to answer");
        assert_eq!(route, Route::Library, "the button does not open the game");
    }
}
