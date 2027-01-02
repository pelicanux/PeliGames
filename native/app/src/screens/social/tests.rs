//! The panel of the community in the window.
use super::{Event, Social};
use crate::{
    screens::{
        appimage::tests::{Computer, Profile, click, launcher},
        community::{gallery::GalleryChange, made_up},
        titlebar,
    },
    state::Shell,
};
use gpui::{
    Context, Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point,
    TestAppContext, VisualTestContext, point, px,
};
use peligames_desktop::{
    dock::Position,
    matrix::chat::{Backdrop, CardStyle, Frame, MemberKind, NameStyle},
};
use std::{cell::RefCell, path::PathBuf, rc::Rc, time::Duration};

mod bring;
mod chat;
mod rooms;
mod side;

const PANEL: &str = "social-panel";

struct Window<'a> {
    shell: Entity<Shell>,
    cx: &'a mut VisualTestContext,
    asked: Rc<RefCell<Vec<Event>>>,
    _profile: Profile,
}

/// The launcher with the community connected and what the panel asks for.
fn window<'a>(name: &str, cx: &'a mut TestAppContext) -> Window<'a> {
    cx.update(crate::widgets::input::init);
    let (profile, shell, _, cx) = launcher(name, Computer::default(), cx);
    let asked = Rc::new(RefCell::new(vec![]));
    let kept = asked.clone();
    shell.update(cx, |shell, cx| {
        made_up::connect(shell);
        made_up::gather(shell);
        made_up::open_gallery(
            shell,
            &[("ana", "Bela vista", Some("Game 01")), ("jogador", "", None)],
        );
        made_up::comment(shell, "jogador", "Onde fica?");
        cx.subscribe(&shell.social, move |_, _, event, _| {
            if !matches!(event, Event::Load | Event::Opened) {
                kept.borrow_mut().push(event.clone());
            }
        })
        .detach();
        cx.notify();
    });
    cx.run_until_parked();
    Window { shell, cx, asked, _profile: profile }
}

impl Window<'_> {
    fn shows(&mut self, id: &'static str) -> bool {
        self.cx.debug_bounds(id).is_some()
    }

    fn click(&mut self, id: &'static str) {
        click(self.cx, id);
    }

    fn right_click(&mut self, id: &'static str) {
        let position = self.cx.debug_bounds(id).expect(id).center();
        self.cx.simulate_mouse_down(position, MouseButton::Right, Modifiers::default());
        self.cx.simulate_mouse_up(position, MouseButton::Right, Modifiers::default());
        self.cx.run_until_parked();
    }

    /// `count` clicks in a row in the same place.
    fn clicks(&mut self, position: Point<Pixels>, count: usize) {
        for click_count in 1..=count {
            let (button, modifiers) = (MouseButton::Left, Modifiers::default());
            let down =
                MouseDownEvent { button, position, modifiers, click_count, first_mouse: false };
            self.cx.simulate_event(down);
            self.cx.simulate_event(MouseUpEvent { button, position, modifiers, click_count });
        }
        self.cx.run_until_parked();
    }

    fn press(&mut self, key: &str) {
        self.cx.simulate_keystrokes(key);
        self.cx.run_until_parked();
    }

    fn last(&self) -> Option<Event> {
        self.asked.borrow().last().cloned()
    }

    fn social<R>(&mut self, change: impl FnOnce(&mut Social, &mut Context<Social>) -> R) -> R {
        let social = self.shell.read_with(self.cx, |shell, _| shell.social.clone());
        let result = social.update(self.cx, change);
        self.cx.run_until_parked();
        result
    }
}

#[gpui::test]
fn the_panel_opens_on_the_side_without_the_dock_and_closes(cx: &mut TestAppContext) {
    let mut window = window("social-side", cx);
    assert!(!window.shows(PANEL));
    window.click("social");
    let panel = window.cx.debug_bounds(PANEL).unwrap();
    // The window has a border of one pixel.
    assert_eq!((panel.right(), panel.bottom()), (px(1279.), px(819.)));
    assert_eq!(panel.top(), px(1. + titlebar::HEIGHT));

    window.shell.update(window.cx, |shell, cx| {
        made_up::entitle(shell, "owner");
        shell.preferences.dock.position = Position::Right;
        cx.notify();
    });
    window.cx.run_until_parked();
    assert_eq!(window.cx.debug_bounds(PANEL).unwrap().left(), px(1.));

    window.press("escape");
    assert!(!window.shows(PANEL));
    window.click("social");
    window.click("social-close");
    assert!(!window.shows(PANEL));
}

#[gpui::test]
fn posts_are_liked_and_an_own_comment_is_written_again(cx: &mut TestAppContext) {
    let mut window = window("social-talk", cx);
    window.click("social");
    window.click("social-like-$post0");
    assert_eq!(window.last(), Some(Event::Like("$post0".into())));

    window.click("social-comment-$post0");
    window.cx.simulate_input("Que legal");
    window.press("enter");
    let said = GalleryChange::Comment { post: "$post0".into(), text: "Que legal".into() };
    assert_eq!(window.last(), Some(Event::Change(said)));
    assert!(window.social(|social, cx| social.comment.read(cx).content.is_empty()));

    window.click("social-said-menu-$comment");
    assert!(window.shows("social-copy-$comment"));
    assert!(!window.shows("social-erase-$comment"), "it is of someone else");
    window.press("escape");
    window.social(|social, _| social.scroll.scroll.scroll_to_bottom());
    window.click("social-said-menu-$comment-jogador");
    window.click("social-rewrite-$comment-jogador");
    window.cx.simulate_input("!");
    window.press("enter");
    let comment = String::from("$comment-jogador");
    let again = GalleryChange::Edit { comment: comment.clone(), text: "Onde fica?!".into() };
    assert_eq!(window.last(), Some(Event::Change(again)));
    assert!(!window.shows("social-edit"));

    let asked = window.asked.borrow().len();
    window.click("social-said-menu-$comment-jogador");
    window.click("social-erase-$comment-jogador");
    assert_eq!(window.asked.borrow().len(), asked, "the first time only asks");
    window.click("social-erase-$comment-jogador");
    assert_eq!(window.last(), Some(Event::Change(GalleryChange::Delete { post: comment })));
}

#[gpui::test]
fn a_post_may_be_only_a_text_and_waits_until_it_is_sent(cx: &mut TestAppContext) {
    let mut window = window("social-compose", cx);
    window.click("social");
    assert!(window.shows("social-publish") && !window.shows("social-post"), "it is there at once");
    for add in ["social-add-picture", "social-add-gif", "social-add-video"] {
        assert!(window.shows(add), "{add}");
    }
    window.click("social-publish");
    assert_eq!(window.last(), None, "there is nothing to post");
    window.cx.simulate_input("Zerei");
    window.press("enter");
    window.cx.simulate_input("de novo!");
    window.press("escape");
    assert!(!window.shows(PANEL));

    window.click("social");
    window.click("social-publish");
    let text = String::from("Zerei\nde novo!");
    let post = GalleryChange::Post { text, files: vec![], game: None };
    assert_eq!(window.last(), Some(Event::Change(post)));
    assert!(window.social(|social, cx| social.text.read(cx).content.is_empty()));
}

#[gpui::test]
fn the_right_button_copies_and_pastes(cx: &mut TestAppContext) {
    let mut window = window("social-right-button", cx);
    let copied = |window: &mut Window| window.cx.read_from_clipboard().and_then(|item| item.text());
    window.click("social");
    window.right_click("social-words-$post0");
    window.click("social-copy-$post0");
    assert_eq!(copied(&mut window).as_deref(), Some("Bela vista"));

    let text =
        |window: &mut Window| window.social(|social, cx| social.text.read(cx).content.to_string());
    window.right_click("social-text");
    window.click("field-paste");
    assert_eq!(text(&mut window), "Bela vista");
    assert!(!window.shows("field-menu"));
    window.right_click("social-text");
    window.click("field-select-all");
    window.right_click("social-text");
    window.press("escape");
    assert!(!window.shows("field-menu") && window.shows(PANEL), "only the menu is left");

    // Two clicks select the word under the mouse, and three the line.
    let field = window.cx.debug_bounds("social-text").unwrap();
    let word = field.origin + point(px(10.), px(18.));
    window.clicks(word, 2);
    window.cx.simulate_input("Linda");
    assert_eq!(text(&mut window), "Linda vista");
    window.clicks(word, 3);
    window.right_click("social-text");
    window.click("field-cut");
    assert_eq!(text(&mut window), "");
    assert_eq!(copied(&mut window).as_deref(), Some("Linda vista"));
}

#[gpui::test]
fn the_top_posts_when_the_composer_is_out_of_sight(cx: &mut TestAppContext) {
    let mut window = window("social-top-post", cx);
    window.click("social");
    window.click("social-text");
    window.cx.simulate_input("Zerei");
    assert!(!window.shows("social-post"));
    window.social(|social, cx| {
        social.scroll.scroll.set_offset(point(px(0.), px(-250.)));
        cx.notify();
    });
    let place = |window: &mut Window| window.social(|social, _| social.scroll.scroll.offset().y);
    let before = place(&mut window);
    assert!(before < px(0.));
    window.click("social-post");
    assert!(window.shows("social-text") && !window.shows("social-first-composer"));
    window.cx.simulate_input("!");
    assert_eq!(window.social(|social, cx| social.text.read(cx).content.to_string()), "Zerei!");
    window.press("escape");
    assert!(window.shows("social-post") && window.shows(PANEL));
    assert_eq!(place(&mut window), before, "the posts are where they were");
}

#[gpui::test]
fn a_file_goes_with_the_post_and_can_be_taken_out(cx: &mut TestAppContext) {
    let mut window = window("social-attach", cx);
    window.click("social");
    window.click("social-text");
    let file = PathBuf::from("/fixture/clip.mp4");
    window.social(|social, cx| social.attach(vec![file.clone()], cx));
    window.click("social-remove-file-0");
    assert!(!window.shows("social-remove-file-0"));
    let pictures = ["a.png", "b.png"].map(PathBuf::from);
    window.social(|social, cx| social.attach(pictures.to_vec(), cx));
    window.click("social-remove-file-0");
    window.social(|social, _| assert_eq!(social.draft.files, pictures[1..]));
    window.social(|social, cx| {
        social.draft.game = Some("Game 01".into());
        social.attach(vec![file.clone()], cx);
    });
    window.click("social-publish");
    let game = Some("Game 01".into());
    let post = GalleryChange::Post { text: String::new(), files: vec![file], game };
    assert_eq!(window.last(), Some(Event::Change(post)));
}

#[gpui::test]
fn texts_and_videos_are_shown_and_a_video_is_played(cx: &mut TestAppContext) {
    let mut window = window("social-kinds", cx);
    window.shell.update(window.cx, |shell, _| {
        made_up::becomes(shell, 0, None);
        made_up::becomes(shell, 1, Some(("m.video", "video/mp4")));
    });
    window.click("social");
    assert!(window.shows("social-words-$post0") && !window.shows("social-open-$post0"));
    window.social(|social, cx| {
        social.scroll.scroll.set_offset(point(px(0.), px(-250.)));
        cx.notify();
    });
    window.click("social-play-$post1");
    assert_eq!(window.last(), Some(Event::Play("$post1".into())));
    assert!(!window.shows("social-opened"), "the card under it is not pressed too");
    window.shell.read_with(window.cx, |shell, _| assert!(shell.playing("$post1").is_some()));
    window.click("social-play-$post1");
    window.shell.read_with(window.cx, |shell, _| assert!(shell.playing("$post1").is_none()));

    let panel = |window: &mut Window| window.cx.debug_bounds(PANEL).unwrap().size;
    let list = panel(&mut window);
    window.click("social-words-$post0");
    assert!(window.shows("social-opened") && window.shows("social-write"));
    let text = panel(&mut window);
    window.press("escape");
    // The middle of the picture is the button that plays.
    window.social(|social, cx| {
        social.scroll.scroll.scroll_to_bottom();
        cx.notify();
    });
    window.cx.run_until_parked();
    window.click("social-comment-$post1");
    let picture = panel(&mut window);
    assert!(list.width < text.width && text.width < picture.width);
    assert!(list.height == text.height && text.height == picture.height);
}

#[gpui::test]
fn the_panel_grows_little_by_little_and_keeps_the_post_while_it_goes_back(cx: &mut TestAppContext) {
    let mut window = window("social-spread", cx);
    window.click("social");
    window.shell.update(window.cx, |shell, cx| {
        shell.preferences.reduce_motion = false;
        cx.notify();
    });
    window.cx.run_until_parked();
    let mut later = |window: &mut Window| {
        window.cx.executor().advance_clock(Duration::from_millis(120));
        window.social(|_, cx| cx.notify());
        window.cx.debug_bounds(PANEL).unwrap().size.width
    };
    let mut widths = vec![later(&mut window)];
    window.click("social-comment-$post0");
    widths.extend((0..4).map(|_| later(&mut window)));
    assert!(widths[0] < widths[1] && widths[1] < widths[2] && widths[2] < widths[4], "{widths:?}");
    window.press("escape");
    let back = later(&mut window);
    assert!(widths[0] < back && back < widths[4], "{back:?}");
    assert!(window.shows("social-opened"), "it is still seen on the way");
    for _ in 0..4 {
        later(&mut window);
    }
    assert!(!window.shows("social-opened"));
    assert_eq!(later(&mut window), widths[0]);
}

#[gpui::test]
fn any_game_is_found_by_its_name_and_tagged(cx: &mut TestAppContext) {
    let mut window = window("social-games", cx);
    window.shell.update(window.cx, |shell, cx| {
        shell.games = ["Zebra Racing", "Aurora"].map(made_up::game).into();
        cx.notify();
    });
    window.click("social");
    window.click("social-text");
    assert!(!window.shows("social-search-game"));
    window.click("social-tag-game");
    assert!(window.shows("social-game-1"), "all of them at first");
    window.cx.simulate_input("zEB");
    window.cx.run_until_parked();
    assert!(window.shows("social-game-0") && !window.shows("social-game-1"));
    window.press("enter");
    assert!(!window.shows("social-search-game") && window.shows("social-tagged"));
    let game = |window: &mut Window| window.social(|social, _| social.draft.game.clone());
    assert_eq!(game(&mut window).as_deref(), Some("Zebra Racing"));
    window.cx.simulate_input("oi");
    assert!(window.social(|social, cx| social.text.read(cx).content == "oi"), "back to the text");
    window.click("social-untag-game");
    assert_eq!(game(&mut window), None);
}

#[gpui::test]
fn emojis_go_where_the_caret_is(cx: &mut TestAppContext) {
    let mut window = window("social-emojis", cx);
    window.click("social");
    window.click("social-text");
    window.cx.simulate_input("ab");
    window.press("left");
    window.click("social-emoji");
    window.click("emoji-0");
    window.click("emoji-kind-3");
    window.click("emoji-0");
    window.cx.simulate_input("!");
    let text = window.social(|social, cx| social.text.read(cx).content.to_string());
    assert_eq!(text, "a😀🎮!b");

    window.click("social-emoji");
    window.click("social-comment-$post0");
    assert!(!window.shows("emoji-picker"));
    window.click("social-comment-emoji");
    window.click("emoji-0");
    window.press("enter");
    let said = GalleryChange::Comment { post: "$post0".into(), text: "🎮".into() };
    assert_eq!(window.last(), Some(Event::Change(said)));
}

#[gpui::test]
fn a_long_text_scrolls_inside_its_field(cx: &mut TestAppContext) {
    let mut window = window("social-long-text", cx);
    window.click("social");
    window.click("social-text");
    let height = |window: &mut Window| window.cx.debug_bounds("social-text").unwrap().size.height;
    let mut heights = vec![height(&mut window)];
    for _ in 0..3 {
        for _ in 0..12 {
            window.cx.simulate_input("a");
            window.press("enter");
        }
        heights.push(height(&mut window));
    }
    assert!(heights[0] < heights[1], "it grows a little");
    assert!(heights[1] == heights[2] && heights[2] == heights[3], "{heights:?}");
    let offset = |window: &mut Window| {
        window.social(|social, cx| social.text.read(cx).roll.scroll.offset().y)
    };
    let end = offset(&mut window);
    assert!(end < px(-300.), "what is being written is seen: {end:?}");
    for _ in 0..36 {
        window.press("up");
    }
    assert_eq!(offset(&mut window), px(0.), "and so is where the caret goes");
    assert!(window.shows("social-publish"));
}

#[gpui::test]
fn a_click_outside_closes_the_panel_and_presses_nothing(cx: &mut TestAppContext) {
    let mut window = window("social-outside", cx);
    let route = |window: &mut Window| {
        window.shell.read_with(window.cx, |shell, _| format!("{:?}", shell.route))
    };
    let before = route(&mut window);
    for open_post in [false, true] {
        window.click("social");
        if open_post {
            window.click("social-comment-$post0");
            let opened = window.cx.debug_bounds("social-opened").unwrap();
            let back = window.cx.debug_bounds("social-close-post").unwrap();
            assert!(back.left() - opened.left() < px(30.) && back.top() - opened.top() < px(30.));
        }
        // Over the first destination of the dock.
        let beside = gpui::point(px(40.), px(240.));
        window.cx.simulate_click(beside, Default::default());
        window.cx.run_until_parked();
        assert!(!window.shows(PANEL) && !window.shows("social-opened"));
        assert_eq!(route(&mut window), before);
    }
}

#[gpui::test]
fn the_edge_stretches_the_panel_and_two_clicks_give_it_back(cx: &mut TestAppContext) {
    let mut window = window("social-edge", cx);
    window.click("social");
    let width = |window: &mut Window| window.cx.debug_bounds(PANEL).unwrap().size.width;
    let before = width(&mut window);
    let edge = window.cx.debug_bounds("social-edge").unwrap().center();
    let to = gpui::point(edge.x - px(300.), edge.y);
    let left = gpui::MouseButton::Left;
    window.cx.simulate_mouse_down(edge, left, Default::default());
    window.cx.simulate_mouse_move(to, left, Default::default());
    window.cx.simulate_mouse_up(to, left, Default::default());
    window.cx.run_until_parked();
    let wide = width(&mut window);
    assert!((wide - before - px(300.)).abs() < px(12.), "{before:?} {wide:?}");
    let kept = |window: &mut Window| {
        window.shell.read_with(window.cx, |shell, _| shell.preferences.matrix.panel_width)
    };
    assert!(kept(&mut window).is_some());
    let first = window.cx.debug_bounds("social-post-$post0").unwrap();
    let second = window.cx.debug_bounds("social-post-$post1").unwrap();
    assert!(first.top() == second.top() || first.right() > second.left());

    let edge = window.cx.debug_bounds("social-edge").unwrap().center();
    let event = gpui::MouseDownEvent {
        button: left,
        position: edge,
        modifiers: Default::default(),
        click_count: 2,
        first_mouse: false,
    };
    window.cx.simulate_event(event);
    window.cx.run_until_parked();
    assert_eq!((width(&mut window), kept(&mut window)), (before, None));
}

#[gpui::test]
fn the_edge_lets_go_of_the_mouse_wherever_it_is_released(cx: &mut TestAppContext) {
    let mut window = window("social-edge-release", cx);
    window.click("social");
    let left = gpui::MouseButton::Left;
    let held = |window: &mut Window| window.social(|social, _| social.stretching.is_some());
    // Released outside the window, which nobody tells, and then back.
    let edge = window.cx.debug_bounds("social-edge").unwrap().center();
    window.cx.simulate_mouse_down(edge, left, Default::default());
    assert!(held(&mut window));
    let to = gpui::point(edge.x - px(200.), edge.y);
    window.cx.simulate_mouse_move(to, None, Default::default());
    assert!(!held(&mut window));
    // Released over the title bar.
    let edge = window.cx.debug_bounds("social-edge").unwrap().center();
    window.cx.simulate_mouse_down(edge, left, Default::default());
    window.cx.simulate_mouse_up(gpui::point(edge.x, px(5.)), left, Default::default());
    assert!(!held(&mut window));
}

#[gpui::test]
fn a_picture_is_seen_in_the_whole_screen_and_closer(cx: &mut TestAppContext) {
    let mut window = window("social-viewer", cx);
    window.shell.update(window.cx, |shell, _| made_up::more_pictures(shell, 2));
    window.click("social");
    let covers = |window: &mut Window| window.cx.update(|window, _| window.is_fullscreen());
    window.click("social-view-$post0");
    assert!(covers(&mut window));
    // The desktop answers with a window of another size, which is drawn again.
    window.shell.update(window.cx, |_, cx| cx.notify());
    window.cx.run_until_parked();
    let all = window.cx.debug_bounds("social-viewer").unwrap();
    assert!(all.top() < px(4.) && all.left() < px(4.), "also over the title bar");
    let all = all.size;
    let viewed = |window: &mut Window| window.cx.debug_bounds("social-viewed").unwrap().size;
    assert_eq!(viewed(&mut window), all);
    assert!(!window.shows("social-opened"), "the post under the button was not opened");
    window.press("right");
    assert!(window.shows("social-view-previous-$post0"));
    // A click brings it closer, and another one takes it back.
    window.click("social-viewer");
    assert!(viewed(&mut window).width > all.width * 2.);
    window.click("social-viewer");
    assert_eq!(viewed(&mut window), all);
    window.press("escape");
    assert!(!window.shows("social-viewer") && window.shows(PANEL));
    assert!(!covers(&mut window), "the window is back as it was");

    window.click("social-open-$post0");
    // Only the button takes the whole screen.
    window.click("social-opened-picture");
    assert!(!window.shows("social-viewer"));
    window.click("social-opened-view-$post0");
    assert!(window.shows("social-viewer"));
    window.click("social-view-close");
    assert!(!window.shows("social-viewer") && window.shows("social-opened"));
}

#[gpui::test]
fn the_library_tells_how_many_are_around_and_opens_the_panel(cx: &mut TestAppContext) {
    let mut window = window("social-entry", cx);
    let hint =
        |window: &mut Window| window.shell.read_with(window.cx, |shell, _| shell.community_hint());
    assert_eq!(hint(&mut window), "2 pessoas online", "Ana and Bruno, without the person");
    assert!(window.shows("social-count"));
    window.click("social");
    assert!(window.shows(PANEL));
    window.press("escape");
    assert!(!window.shows(PANEL));

    window.shell.update(window.cx, |shell, cx| {
        shell.community.session.user_id = None;
        cx.notify();
    });
    window.cx.run_until_parked();
    assert_eq!(hint(&mut window), "A turma do PeliGames");
    assert!(!window.shows("social-count"));
}

#[gpui::test]
fn a_post_is_deleted_from_its_menu(cx: &mut TestAppContext) {
    let mut window = window("social-menu", cx);
    window.click("social");
    window.click("social-menu-$post0");
    assert!(window.shows("social-report-$post0") && !window.shows("social-delete-$post0"));
    assert!(!window.shows("social-opened"), "the post under the button was not opened");
    window.press("escape");
    assert!(!window.shows("social-menu") && window.shows(PANEL));

    window.shell.update(window.cx, |shell, cx| {
        shell.community.session.user_id = Some(made_up::user("ana"));
        cx.notify();
    });
    window.click("social-open-$post0");
    let button = window.cx.debug_bounds("social-opened-menu-$post0").expect("over the picture");
    let column = window.cx.debug_bounds("social-talk").unwrap();
    assert!(button.right() < column.left(), "not in the column of the comments");
    window.click("social-opened-menu-$post0");
    window.click("social-delete-$post0");
    assert_eq!(window.last(), None, "it asks once more");
    window.click("social-delete-$post0");
    let post = "$post0".to_owned();
    assert_eq!(window.last(), Some(Event::Change(GalleryChange::Delete { post })));
}

#[gpui::test]
fn the_pictures_of_a_post_are_turned_at_its_sides(cx: &mut TestAppContext) {
    let mut window = window("social-turns", cx);
    window.shell.update(window.cx, |shell, _| made_up::more_pictures(shell, 2));
    window.click("social");
    let place =
        |window: &mut Window| window.social(|social, _| social.turned.get("$post0").copied());
    assert!(!window.shows("social-next-$post1"), "it has only one");
    assert!(!window.shows("social-previous-$post0"));
    window.click("social-next-$post0");
    assert_eq!(place(&mut window), Some(1));
    assert!(!window.shows("social-opened"), "the post under the button was not opened");

    window.click("social-open-$post0");
    let post = window.cx.debug_bounds("social-opened").unwrap();
    let menu = window.cx.debug_bounds("social-opened-menu-$post0").unwrap();
    assert!(menu.top() - post.top() < px(20.), "the picture goes up to the top");
    window.click("social-opened-next-$post0");
    assert_eq!(place(&mut window), Some(2));
    assert!(!window.shows("social-opened-next-$post0"), "it is the last one");
    window.press("left");
    assert_eq!(place(&mut window), Some(1));

    window.click("social-write");
    window.cx.simulate_input("oi");
    window.press("right");
    assert_eq!(place(&mut window), Some(1), "the arrows are of who is writing");
}

#[gpui::test]
fn the_members_who_are_around_come_first(cx: &mut TestAppContext) {
    let mut window = window("social-members", cx);
    window.click("social");
    window.click("social-around");
    let top = |window: &mut Window, id| window.cx.debug_bounds(id).expect(id).top();
    let ana = top(&mut window, "social-member-@ana:example.org");
    let bruno = top(&mut window, "social-member-@bruno:example.org");
    let clara = top(&mut window, "social-member-@clara:example.org");
    assert!(ana < bruno && bruno < clara, "who plays, who is around and the others");
    assert!(!window.shows("social-member-@_discord_42:example.org"));
    assert!(!window.shows(ME), "the person is already at the top");
    window.click("social-back");
    assert!(window.shows("social-text"));
}

const ME: &str = "social-member-@jogador:example.org";

#[gpui::test]
fn the_address_is_copied_without_leaving_for_the_profile(cx: &mut TestAppContext) {
    let mut window = window("social-address", cx);
    window.click("social");
    let photo = window.cx.debug_bounds("social-profile").unwrap();
    window.clicks(point(photo.right() + px(40.), photo.top() + px(2.)), 1);
    assert!(window.shows(PANEL) && window.last().is_none(), "only the picture opens the profile");
    window.click("social-address");
    let copied = window.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("@jogador:example.org"));
    assert_ne!(window.last(), Some(Event::Profile));

    // It is also in the settings of the account.
    window.cx.write_to_clipboard(gpui::ClipboardItem::new_string("outro".into()));
    window.click("social-profile");
    window.click("ms-copy-address");
    let copied = window.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("@jogador:example.org"));
}

#[gpui::test]
fn someone_is_found_in_the_list_or_by_the_address(cx: &mut TestAppContext) {
    use crate::screens::community::friends::FriendChange;
    let mut window = window("social-find", cx);
    window.click("social");
    window.click("social-around");
    window.click("social-tab-friends");
    window.click("social-find-person");
    window.cx.simulate_input("bru");
    window.cx.run_until_parked();
    assert!(window.shows("social-member-@bruno:example.org"));
    assert!(!window.shows("social-member-@ana:example.org"));
    assert!(!window.shows("social-talk-@bru:matrix.org"), "the list has who was looked for");

    window.press("ctrl-a");
    window.cx.simulate_input("@rita:casa.example");
    window.click("social-talk-@rita:casa.example");
    let added = Event::Friend("@rita:casa.example".into(), FriendChange::Add);
    assert_eq!(window.last(), Some(added));
    assert!(window.shows("social-chat-waiting"), "the invite was sent");
}

#[gpui::test]
fn the_person_chooses_whose_presence_the_panel_shows(cx: &mut TestAppContext) {
    let mut window = window("social-circles", cx);
    let only_friends = |window: &mut Window| {
        window.shell.read_with(window.cx, |shell, _| shell.preferences.matrix.panel_friends)
    };
    window.click("social");
    window.click("social-around");
    assert!(!window.shows("social-show-circle"), "everyone is what comes first");
    window.click("social-tab-friends");
    assert!(window.shows("social-member-@ana:example.org") && !window.shows(ME));
    window.click("social-show-circle");
    assert!(only_friends(&mut window) && !window.shows("social-show-circle"));

    // Davi asks for a friendship.
    window.click("social-accept-@davi:example.org");
    let accepts = |event: Option<Event>| matches!(event, Some(Event::Friend(user, crate::screens::community::friends::FriendChange::Accept { .. })) if user.starts_with("@davi"));
    assert!(accepts(window.last()));
    assert!(!window.shows("social-accept-@davi:example.org"));

    window.click("social-back");
    window.click("social-around");
    assert!(!window.shows("social-show-circle"), "opens in the friends");
    window.click("social-tab-everyone");
    window.click("social-show-circle");
    assert!(!only_friends(&mut window));
}

#[gpui::test]
fn a_post_opens_over_the_panel_and_goes_back_to_it(cx: &mut TestAppContext) {
    let mut window = window("social-opened", cx);
    window.click("social");
    for leave in ["back", "escape"] {
        window.click("social-open-$post0");
        let post = window.cx.debug_bounds("social-opened").expect("opened");
        let panel = window.cx.debug_bounds(PANEL).unwrap();
        assert!(panel.size.width > px(1000.), "the panel gets wider for it");
        assert!(post.size.height > panel.size.height - px(4.), "as high as the panel");
        match leave {
            "back" => window.click("social-close-post"),
            _ => window.press("escape"),
        }
        assert!(!window.shows("social-opened") && window.shows(PANEL), "{leave}");
    }
    window.press("escape");
    assert!(!window.shows(PANEL));
}

#[gpui::test]
fn the_list_shows_the_last_comments_and_the_post_all_of_them(cx: &mut TestAppContext) {
    let mut window = window("social-many", cx);
    window.click("social");
    assert!(!window.shows("social-more-$post0"), "two are all there");
    let height =
        |window: &mut Window| window.cx.debug_bounds("social-post-$post0").unwrap().size.height;
    let few = height(&mut window);
    window.shell.update(window.cx, |shell, cx| {
        for index in 0..30 {
            made_up::comment(shell, "ana", &format!("{index} {}", "muito longo ".repeat(40)));
        }
        cx.notify();
    });
    window.cx.run_until_parked();
    assert!(height(&mut window) < few + px(150.), "the post does not grow without end");
    window.click("social-more-$post0");
    assert!(window.shows("social-opened") && window.shows("social-write"));
    let opened = window.cx.debug_bounds("social-opened").unwrap();
    let field = window.cx.debug_bounds("social-write").unwrap();
    assert!(field.bottom() < opened.bottom(), "the field is always in sight");
}

#[gpui::test]
fn without_an_account_the_panel_leads_to_where_it_is_connected(cx: &mut TestAppContext) {
    let mut window = window("social-connect", cx);
    window.shell.update(window.cx, |shell, _| {
        shell.community.session.ready = false;
        shell.community.session.user_id = None;
    });
    window.click("social");
    assert!(!window.shows("social-text"));
    window.click("social-action");
    assert_eq!(window.last(), Some(Event::Connect));
    assert!(!window.shows(PANEL));
    let route = window.shell.read_with(window.cx, |shell, _| shell.route.clone());
    assert!(matches!(route, crate::navigation::Route::Community));
}

/// Presses `id`, which may be out of sight in the settings.
fn press_setting(window: &mut Window, id: &'static str) {
    let place = window.cx.debug_bounds(id).unwrap().center().y;
    window.shell.update(window.cx, |shell, cx| {
        let modal = shell.community.settings.settings_modal.as_ref().unwrap();
        let scroll = &modal.scroll.scroll;
        let middle = scroll.bounds().center().y;
        scroll.set_offset(scroll.offset() + point(px(0.), middle - place));
        cx.notify();
    });
    window.cx.run_until_parked();
    window.click(id);
}

#[gpui::test]
fn a_member_chooses_how_to_appear_and_the_others_only_try(cx: &mut TestAppContext) {
    let mut window = window("social-card", cx);
    let me = made_up::user("jogador");
    window.click("social");
    // The panel only shows the profile, which is changed in one place.
    window.click("social-profile");
    assert!(!window.shows(PANEL) && window.shows("ms-my-card"));
    press_setting(&mut window, "card-name-gold");
    let gold = CardStyle { name: NameStyle::Gold, ..Default::default() };
    assert!(window.shows("card-join") && window.shows("card-discord"));
    window.shell.read_with(window.cx, |shell, _| {
        assert_eq!(shell.preferences.matrix.card, None, "a try is not kept");
        assert_eq!(shell.member_card(&me), None);
    });

    window.shell.update(window.cx, |shell, cx| {
        made_up::entitle(shell, "owner");
        cx.notify();
    });
    window.cx.run_until_parked();
    assert!(!window.shows("card-join"));
    press_setting(&mut window, "card-frame-coin");
    press_setting(&mut window, "card-backdrop-valley");
    press_setting(&mut window, "card-seal");
    let chosen = CardStyle { frame: Frame::Coin, backdrop: Backdrop::Valley, seal: false, ..gold };
    window.shell.read_with(window.cx, |shell, _| {
        assert_eq!(shell.preferences.matrix.card, Some(chosen));
        let card = shell.member_card(&me).unwrap();
        assert_eq!((card.style, card.kind), (chosen, MemberKind::Creator));
    });

    window.press("escape");
    assert!(!window.shows("card-seal"));

    // Without the benefit it is not seen, and it is still kept.
    window.shell.update(window.cx, |shell, _| {
        shell.connections.cards[peligames_desktop::connections::Service::Discord.index()].benefit =
            None;
        assert_eq!(shell.member_card(&me), None);
        assert_eq!(shell.preferences.matrix.card, Some(chosen));
    });
}

#[gpui::test]
fn the_look_of_another_member_ends_with_the_proof(cx: &mut TestAppContext) {
    let mut window = window("social-proof", cx);
    let ana = made_up::user("ana");
    window.click("social");
    assert!(!window.shows("cartridge-6-months"));
    for (left, seen) in [(60_000, true), (-1, false)] {
        window.shell.update(window.cx, |shell, cx| {
            made_up::member(shell, "ana", CardStyle::default(), left);
            assert_eq!(shell.member_card(&ana).is_some(), seen);
            cx.notify();
        });
        window.cx.run_until_parked();
        assert_eq!(window.shows("cartridge-6-months"), seen);
    }
}

#[gpui::test]
fn the_cartridge_follows_what_the_service_tells(cx: &mut TestAppContext) {
    let mut window = window("social-cartridge", cx);
    window.click("social");
    window.click("social-profile");
    let selectors = [
        "own-cartridge-new",
        "own-cartridge-6-months",
        "own-cartridge-10-years",
        "own-cartridge-channel-2",
    ];
    for (benefit, told, expected) in [
        ("booster", None, None),
        ("booster", Some(0), Some(0)),
        ("booster", Some(30), None),
        ("booster", Some(200), Some(1)),
        ("youtube", None, None),
        ("youtube", Some(2), Some(3)),
        ("owner", None, Some(2)),
    ] {
        window.shell.update(window.cx, |shell, cx| {
            made_up::entitle(shell, benefit);
            let discord = peligames_desktop::connections::Service::Discord.index();
            let account = &mut shell.connections.cards[discord];
            account.member_days = told.filter(|_| benefit == "booster");
            account.channel_level = told.filter(|_| benefit == "youtube");
            cx.notify();
        });
        window.cx.run_until_parked();
        for (index, selector) in selectors.into_iter().enumerate() {
            assert_eq!(window.shows(selector), expected == Some(index), "{benefit} {told:?}");
        }
    }
}

#[gpui::test]
fn the_scrollbar_lets_go_over_the_sidebar_and_outside_the_window(cx: &mut TestAppContext) {
    let mut window = window("library-scrollbar", cx);
    window.shell.update(window.cx, |shell, cx| {
        shell.games = (0..60).map(|i| made_up::game(&format!("Game {i}"))).collect();
        cx.notify();
    });
    window.cx.run_until_parked();
    let left = gpui::MouseButton::Left;
    let bar = window.cx.debug_bounds("library-scrollbar").unwrap();
    let thumb = gpui::point(bar.center().x, bar.top() + px(30.));
    let sidebar = window.cx.debug_bounds("sidebar").unwrap();
    let sidebar = gpui::point(sidebar.center().x, px(500.));
    let outside = gpui::point(px(1400.), px(500.));
    for end in [sidebar, outside] {
        let held = |window: &mut Window| {
            window.shell.read_with(window.cx, |s, _| s.library_runtime.scrollbar.is_dragging())
        };
        window.shell.update(window.cx, |s, cx| {
            s.library_runtime.scrollbar.scroll.set_offset(gpui::point(px(0.), px(0.)));
            cx.notify();
        });
        window.cx.run_until_parked();
        window.cx.simulate_mouse_move(thumb, None, Default::default());
        window.cx.run_until_parked();
        window.cx.simulate_mouse_down(thumb, left, Default::default());
        window.cx.run_until_parked();
        assert!(held(&mut window));
        window.cx.simulate_mouse_move(end, left, Default::default());
        window.cx.run_until_parked();
        let offset = |window: &mut Window| {
            window.shell.read_with(window.cx, |s, _| s.library_runtime.scrollbar.scroll.offset().y)
        };
        assert!(offset(&mut window) < px(-100.), "it follows the mouse there");
        window.cx.simulate_mouse_up(end, left, Default::default());
        window.cx.run_until_parked();
        assert!(!held(&mut window));
    }
}
