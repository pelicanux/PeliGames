//! The games played last: the chosen one is bigger and always whole. The one in focus, here or
//! among the covers, lights the background.
use super::*;
use gpui::Modifiers;

const CARDS: [&str; 4] = [
    "recent:PeliGames:/fixture/0",
    "recent:PeliGames:/fixture/1",
    "recent:PeliGames:/fixture/2",
    "recent:PeliGames:/fixture/3",
];
const LIGHTS: [&str; 4] = [
    "spotlight-PeliGames:/fixture/0",
    "spotlight-PeliGames:/fixture/1",
    "spotlight-PeliGames:/fixture/2",
    "spotlight-PeliGames:/fixture/3",
];
const FIRST_COVER: &str = "cover:PeliGames:/fixture/0";

/// Eight games, four of them already played, with a picture each.
fn open<'a>(name: &str, cx: &'a mut TestAppContext) -> Mode<'a> {
    let picture = std::env::temp_dir().join(format!("peligames-{name}-{}.png", std::process::id()));
    image::RgbImage::from_pixel(46, 24, image::Rgb([90, 40, 20])).save(&picture).unwrap();
    let mut games = games(8, 4);
    for game in &mut games {
        game.banner_url = Some(picture.to_string_lossy().into_owned());
    }
    let mut mode = Mode::open(name, games, cx);
    mode.change(|shell, _| shell.preferences.reduce_motion = false);
    mode.settle();
    mode
}

fn area(mode: &mut Mode, selector: &'static str) -> Bounds<Pixels> {
    mode.cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is drawn"))
}

/// The game at `chosen` is the biggest one, in focus and whole on the screen.
fn assert_chosen(mode: &mut Mode, chosen: usize) {
    let width = mode.cx.update(|window, _| window.viewport_size().width);
    let big = area(mode, CARDS[chosen]);
    assert!(big.left() >= px(0.) && big.right() <= width, "{big:?} in {width:?}");
    for (index, card) in CARDS.into_iter().enumerate() {
        let other = area(mode, card);
        assert!(index == chosen || other.size.width < big.size.width * 0.75, "{index}: {other:?}");
        assert!((other.bottom() - big.bottom()).abs() <= px(1.));
    }
}

#[gpui::test]
fn the_row_slides_and_the_chosen_game_is_always_the_biggest(cx: &mut TestAppContext) {
    let mut mode = open("carousel-slide", cx);
    for (width, height) in [(1280., 800.), (1920., 1080.), (960., 640.)] {
        mode.cx.simulate_resize(size(px(width), px(height)));
        mode.settle();
        let start = area(&mut mode, CARDS[0]).left();
        assert!(area(&mut mode, CARDS[3]).right() > px(width), "the last game is cut at the start");
        for chosen in 0..4 {
            assert_eq!(mode.focused(), CARDS[chosen]);
            assert_chosen(&mut mode, chosen);
            assert_ring_around(&mut mode, CARDS[chosen]);
            mode.press("right");
            mode.settle();
        }
        assert_eq!(mode.focused(), CARDS[3], "the end of the row holds the focus");
        assert!(area(&mut mode, CARDS[0]).left() < start);
        mode.press("left left left");
        mode.settle();
        assert_eq!(area(&mut mode, CARDS[0]).left(), start);
    }
}

#[gpui::test]
fn the_movement_goes_through_the_middle_and_can_be_turned_off(cx: &mut TestAppContext) {
    let mut mode = open("carousel-motion", cx);
    let (small, big) = (area(&mut mode, CARDS[1]), area(&mut mode, CARDS[0]));
    mode.press("right");
    mode.change(|_, _| {});
    let between = area(&mut mode, CARDS[1]).size.width;
    assert!(between > small.size.width && between < big.size.width, "{between:?}");
    assert!(mode.shows(LIGHTS[0]) && mode.shows(LIGHTS[1]), "one picture gives way to the other");
    mode.settle();
    assert_eq!(area(&mut mode, CARDS[1]).size, big.size);
    assert!(!mode.shows(LIGHTS[0]) && mode.shows(LIGHTS[1]));

    mode.change(|shell, _| shell.preferences.reduce_motion = true);
    mode.cx.simulate_keystrokes("right");
    assert_eq!(area(&mut mode, CARDS[2]).size, big.size, "there at once");
    assert!(!mode.shows(LIGHTS[1]) && mode.shows(LIGHTS[2]));
}

#[gpui::test]
fn the_covers_keep_the_chosen_game_and_light_the_background_too(cx: &mut TestAppContext) {
    let mut mode = open("carousel-covers", cx);
    mode.press("right right down");
    mode.settle();
    let below = mode.focused();
    assert!(below.starts_with("cover:"), "{below}");
    let light: &'static str = Box::leak(below.replace("cover:", "spotlight-").into_boxed_str());
    assert!(mode.shows(light));
    let lit = LIGHTS.into_iter().filter(|other| *other != light);
    assert!(lit.into_iter().all(|other| !mode.shows(other)), "one picture at a time");
    assert_chosen(&mut mode, 2);
    mode.press("right up");
    mode.settle();
    assert_eq!(mode.focused(), CARDS[2]);
    assert!(mode.shows(LIGHTS[2]));
    mode.press("down");
    assert_ne!(mode.focused(), below, "the covers remember theirs too");

    // The card, its page and back.
    mode.press("up enter right up up enter");
    assert!(mode.shows("full-screen-game"));
    mode.press("escape escape");
    mode.settle();
    assert_eq!(mode.focused(), CARDS[2]);
    assert_chosen(&mut mode, 2);
}

#[gpui::test]
fn without_recent_games_the_covers_take_the_place(cx: &mut TestAppContext) {
    let mut mode = open("carousel-none", cx);
    let before = area(&mut mode, FIRST_COVER).top();
    mode.change(|shell, _| shell.games.iter_mut().for_each(|game| game.last_played = 0));
    mode.settle();
    assert!(CARDS.into_iter().all(|card| !mode.shows(card)));
    assert!(area(&mut mode, FIRST_COVER).top() < before - px(240.));
    let light = mode.focused().replace("cover:", "spotlight-");
    assert!(mode.shows(Box::leak(light.into_boxed_str())), "with the size of the row it has not");
}

#[gpui::test]
fn what_the_mouse_points_at_grows_under_it(cx: &mut TestAppContext) {
    let mut mode = open("carousel-mouse", cx);
    let pointed = area(&mut mode, CARDS[2]);
    let mouse = pointed.center() + gpui::point(pointed.size.width / 3., px(0.));
    mode.cx.simulate_mouse_move(mouse, None, Modifiers::default());
    mode.settle();
    assert_chosen(&mut mode, 2);
    assert!(area(&mut mode, CARDS[2]).contains(&mouse));
    let more = mouse + gpui::point(px(1.), px(0.));
    mode.cx.simulate_mouse_move(more, None, Modifiers::default());
    assert_eq!(mode.focused(), CARDS[2], "the mouse did not end over another game");
}
