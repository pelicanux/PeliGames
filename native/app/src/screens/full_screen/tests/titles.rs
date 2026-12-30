//! The titles of the top, what each one shows, the filter and the search.
use super::*;
use crate::screens::appimage::tests::click;
use peligames_desktop::{
    full_screen::Title,
    gamepad::{Button, Signal},
};

const SIDE: &str = "full-screen-side-arrange";
const FILTERS: &str = "full-screen-side-filter";
const LETTERS: &str = "full-screen-letters";
const SEARCH: &str = "full-screen-search";

/// Four games of the launcher, `Game 01` a favorite, and two of the Steam.
fn open<'a>(name: &str, cx: &'a mut TestAppContext) -> Mode<'a> {
    let mut games = games(6, 0);
    games[1].favorite = true;
    for game in &mut games[4..] {
        game.info.launcher = "Steam".into();
    }
    games[5].info.name = "Faróis do Norte".into();
    cx.update(crate::widgets::input::init);
    Mode::open(name, games, cx)
}

impl Mode<'_> {
    fn title(&mut self) -> Title {
        self.shell.read_with(self.cx, |shell, cx| shell.full_screen.read(cx).library.title.clone())
    }

    fn found(&mut self) -> usize {
        self.shell.read_with(self.cx, |shell, cx| {
            let screen = shell.full_screen.read(cx);
            let library = &screen.library;
            shell.games_under(&library.title, &library.filter, &screen.search.query(cx)).len()
        })
    }

    fn titles(&mut self) -> Vec<Title> {
        self.shell.read_with(self.cx, |shell, _| {
            shell.services.preferences().unwrap().full_screen.titles().to_vec()
        })
    }

    fn query(&mut self) -> String {
        self.shell.read_with(self.cx, |shell, cx| shell.full_screen.read(cx).search.query(cx))
    }
}

#[gpui::test]
fn the_shoulders_go_through_the_titles_and_around_the_ends(cx: &mut TestAppContext) {
    let mut mode = open("full-screen-titles", cx);
    mode.connect(&["Pad"]);
    assert_eq!((mode.title(), mode.found()), (Title::Games, 6));
    mode.signal(Signal::Press(Button::RightShoulder));
    assert_eq!((mode.title(), mode.found()), (Title::Favorites, 1));
    assert!(mode.shows("full-screen-pad-lb") && mode.shows("full-screen-pad-rb"));
    assert_eq!(mode.focused(), "cover:PeliGames:/fixture/1");
    mode.press("e");
    assert!(mode.title() == Title::Community && mode.shows("full-screen-community"));
    assert_eq!(mode.focused(), "full-screen-community-matrix");
    mode.press("e");
    assert_eq!(mode.title(), Title::Games);
    mode.press("q q");
    assert_eq!(mode.title(), Title::Favorites);
    click(mode.cx, "full-screen-title-games");
    assert_eq!(mode.title(), Title::Games);

    mode.press("e");
    mode.change(|shell, _| shell.games[1].favorite = false);
    assert!(mode.shows("full-screen-nothing"), "an empty title says why");
}

#[gpui::test]
fn the_directions_reach_the_titles_over_the_search(cx: &mut TestAppContext) {
    let mut mode = open("full-screen-titles-keys", cx);
    mode.press("up up");
    assert_eq!(mode.focused(), "full-screen-title-games");
    mode.press("left");
    assert_eq!(mode.focused(), "full-screen-brand");
    mode.press("right right enter");
    assert_eq!(mode.title(), Title::Favorites);
    assert_eq!(mode.focused(), "full-screen-title-favorites", "the focus stays at the top");
    mode.press("down");
    mode.press("up");
    assert_eq!(mode.focused(), "full-screen-title-favorites", "up goes to the open title");
    mode.press("right right");
    assert_eq!(mode.focused(), "full-screen-arrange");
    assert_ring_around(&mut mode, "full-screen-arrange");
}

#[gpui::test]
fn the_person_arranges_the_titles_and_they_are_remembered(cx: &mut TestAppContext) {
    let mut mode = open("full-screen-arrange", cx);
    let steam = Title::Store("Steam".into());
    click(mode.cx, "full-screen-arrange");
    assert!(mode.shows(SIDE));
    click(mode.cx, "full-screen-add-store:Steam");
    assert_eq!(mode.titles().last(), Some(&steam));
    assert!(mode.shows("full-screen-title-store:Steam"));
    for _ in 0..3 {
        click(mode.cx, "full-screen-advance-store:Steam");
    }
    assert_eq!(mode.titles()[0], steam);
    assert!(!mode.shows("full-screen-advance-store:Steam"), "it is already the first");
    click(mode.cx, "full-screen-remove-games");
    assert_eq!(mode.title(), steam, "the title that was open left the top");
    assert_eq!(mode.found(), 2);
    for title in ["full-screen-remove-favorites", "full-screen-remove-community"] {
        click(mode.cx, title);
    }
    assert_eq!(mode.titles(), [steam]);
    assert!(!mode.shows("full-screen-remove-store:Steam"), "the last one stays");
    click(mode.cx, "full-screen-restore");
    assert_eq!(mode.titles(), [Title::Games, Title::Favorites, Title::Community]);
    mode.press("escape");
    assert!(!mode.shows(SIDE) && !mode.shows("full-screen-options") && mode.active());
}

#[gpui::test]
fn the_filter_is_one_button_and_keeps_the_chosen_origins(cx: &mut TestAppContext) {
    let mut mode = open("full-screen-filter", cx);
    click(mode.cx, "full-screen-filter");
    assert!(mode.shows(FILTERS));
    mode.press("down down");
    assert_eq!(mode.focused(), "full-screen-filter-Steam");
    mode.press("enter");
    assert_eq!(mode.found(), 2);
    mode.press("up enter");
    assert_eq!(mode.found(), 6, "more than one can be chosen");
    mode.press("up enter escape");
    assert!(!mode.shows(FILTERS));
    mode.press("e");
    assert!(!mode.shows("full-screen-filter"), "it belongs to all the games");
}

#[gpui::test]
fn what_is_typed_is_searched_at_once_even_without_accents(cx: &mut TestAppContext) {
    let mut mode = open("full-screen-search", cx);
    click(mode.cx, SEARCH);
    mode.cx.simulate_input("far");
    assert_eq!((mode.query().as_str(), mode.found()), ("far", 1));
    mode.press("backspace backspace backspace");
    mode.cx.simulate_input("game q");
    assert_eq!((mode.query().as_str(), mode.found()), ("game q", 0), "letters are not commands");
    assert!(mode.shows("full-screen-nothing") && mode.title() == Title::Games);
    mode.press("backspace backspace enter");
    assert_eq!((mode.query().as_str(), mode.found()), ("game", 5));
    assert_eq!(mode.focused(), "cover:PeliGames:/fixture/0");
    mode.press("escape");
    assert_eq!((mode.query().as_str(), mode.found()), ("", 6), "back forgets the search first");
    assert!(!mode.shows("full-screen-options"));
}

#[gpui::test]
fn the_controller_writes_with_the_letters_on_the_screen(cx: &mut TestAppContext) {
    let mut mode = open("full-screen-letters", cx);
    mode.connect(&["Pad"]);
    let tap = |mode: &mut Mode, button| {
        mode.signal(Signal::Press(button));
        mode.signal(Signal::Release(button));
        mode.wait(100);
    };
    mode.press("up");
    assert_eq!(mode.focused(), SEARCH);
    tap(&mut mode, Button::South);
    assert!(mode.shows(LETTERS));
    assert_eq!(mode.focused(), "full-screen-letter-g");
    tap(&mut mode, Button::South);
    click(mode.cx, "full-screen-letter-a");
    assert_eq!((mode.query().as_str(), mode.found()), ("ga", 5));
    tap(&mut mode, Button::North);
    assert_eq!(mode.query(), "g");
    click(mode.cx, "full-screen-letter-done");
    assert!(!mode.shows(LETTERS));
    assert_eq!(mode.focused(), "cover:PeliGames:/fixture/0");
}
