//! The community in the mode: friends, their panel, the posts and what is written.
use super::*;
use crate::screens::{
    appimage::tests::click,
    community::{
        friends::FriendChange,
        gallery::{Gallery, GalleryChange},
        made_up::{self, user},
    },
    full_screen::{Event, community::Ask},
};
use gpui::{Modifiers, point, px};
use peligames_desktop::{
    gamepad::{Button, Direction, Signal},
    matrix::{
        Stage,
        chat::{Backdrop, CardStyle, Frame, NameStyle},
    },
};
use std::{cell::RefCell, rc::Rc};

const LETTERS: &str = "full-screen-letters";
const PERSON: &str = "full-screen-side-person";

/// The community in the mode, with everything that it asks for.
fn open<'a>(name: &str, cx: &'a mut TestAppContext) -> (Mode<'a>, Rc<RefCell<Vec<Ask>>>) {
    cx.update(crate::widgets::input::init);
    let mut mode = Mode::open(name, games(3, 0), cx);
    mode.change(|shell, _| made_up::connect(shell));
    let asked = Rc::new(RefCell::new(vec![]));
    let kept = asked.clone();
    mode.shell.update(mode.cx, |shell, cx| {
        cx.subscribe(&shell.full_screen, move |_, _, event, _| {
            if let Event::Community(ask) = event
                && !matches!(ask, Ask::Load | Ask::Shown(_))
            {
                kept.borrow_mut().push(ask.clone());
            }
        })
        .detach();
    });
    mode.press("q");
    assert!(mode.shows("full-screen-community"));
    (mode, asked)
}

fn friends<'a>(name: &str, cx: &'a mut TestAppContext) -> (Mode<'a>, Rc<RefCell<Vec<Ask>>>) {
    let (mode, asked) = open(name, cx);
    click(mode.cx, "full-screen-community-friends");
    (mode, asked)
}

impl Mode<'_> {
    fn stage(&mut self, name: &str) -> Option<Stage> {
        self.shell.read_with(self.cx, |shell, _| {
            let friends = shell.matrix_friends();
            friends.iter().find(|friend| friend.user == user(name)).map(|friend| friend.stage)
        })
    }
}

#[gpui::test]
fn the_friends_come_in_order_and_open_a_panel_with_what_can_be_done(cx: &mut TestAppContext) {
    let (mut mode, asked) = friends("community-friends", cx);
    let top = |mode: &mut Mode, id| mode.cx.debug_bounds(id).expect(id).top();
    let order = [
        "full-screen-you",
        "full-screen-friend-@davi:example.org",
        "full-screen-friend-@ana:example.org",
        "full-screen-friend-@clara:example.org",
        "full-screen-friend-@elisa:example.org",
    ];
    let tops: Vec<_> = order.into_iter().map(|id| top(&mut mode, id)).collect();
    assert!(tops.is_sorted() && tops[0] < tops[1], "{tops:?}");

    mode.press("down down down");
    assert_eq!(mode.focused(), order[2]);
    mode.press("enter");
    assert!(mode.shows(PERSON) && mode.shows("full-screen-friend-play"), "the same game");
    mode.press("enter");
    assert!(matches!(&asked.borrow()[..], [Ask::Call(room)] if room.contains("ana")));
    mode.press("escape");
    assert!(!mode.shows(PERSON) && mode.focused() == order[2]);
}

#[gpui::test]
fn a_request_is_accepted_and_a_friend_only_leaves_when_confirmed(cx: &mut TestAppContext) {
    let (mut mode, asked) = friends("community-request", cx);
    click(mode.cx, "full-screen-friend-@davi:example.org");
    click(mode.cx, "full-screen-friend-accept");
    assert_eq!(mode.stage("davi"), Some(Stage::Friends));
    assert!(mode.shows("full-screen-friend-call"), "the panel follows");
    click(mode.cx, "full-screen-friend-refuse");
    assert_eq!(mode.stage("davi"), Some(Stage::Friends), "it asks first");
    click(mode.cx, "full-screen-friend-refuse");
    assert_eq!(mode.stage("davi"), None);
    assert!(!mode.shows(PERSON), "the panel is about nobody");
    assert_eq!(asked.borrow().len(), 2);
}

#[gpui::test]
fn someone_is_found_while_typing_and_invited(cx: &mut TestAppContext) {
    let (mut mode, asked) = friends("community-add", cx);
    mode.change(|shell, _| {
        let names = &mut shell.community.session.names;
        names.insert("@_discord_1:t2bot.io".into(), "Fabiana".into());
    });
    click(mode.cx, "full-screen-community-new");
    mode.cx.simulate_input("fab");
    mode.wait(50);
    assert!(mode.shows("full-screen-person-@fabio:example.org"));
    assert!(!mode.shows("full-screen-person-@_discord_1:t2bot.io"), "nobody would answer");
    assert!(!mode.shows("full-screen-friend-@ana:example.org"));
    mode.press("enter");
    let add = mode.cx.debug_bounds("full-screen-person-@fabio:example.org").unwrap();
    let beside = point(add.left() - px(60.), add.center().y);
    mode.cx.simulate_click(beside, Modifiers::default());
    assert!(asked.borrow().is_empty(), "the card itself invites nobody");
    click(mode.cx, "full-screen-person-@fabio:example.org");
    assert_eq!(asked.borrow()[..], [Ask::Friend(user("fabio"), FriendChange::Add)]);
    assert_eq!(mode.stage("fabio"), Some(Stage::Asked));
    assert!(mode.shows("full-screen-friend-@fabio:example.org"), "it says that it was sent");

    mode.press("escape");
    mode.press("escape");
    assert!(mode.shows("full-screen-you") && !mode.shows("full-screen-options"));
}

#[gpui::test]
fn a_whole_account_is_written_with_the_controller(cx: &mut TestAppContext) {
    let (mut mode, asked) = friends("community-account", cx);
    mode.connect(&["Pad"]);
    mode.aim(Direction::Right);
    assert_eq!(mode.focused(), "full-screen-community-new");
    mode.tap(Button::South);
    assert!(mode.shows(LETTERS) && mode.shows("full-screen-letter-@"));
    for letter in ["full-screen-letter-l", "full-screen-letter-e", "full-screen-letter-o"] {
        click(mode.cx, letter);
    }
    click(mode.cx, "full-screen-letter-done");
    assert!(!mode.shows(LETTERS));
    assert_eq!(mode.focused(), "full-screen-person-@leo:matrix.org");
    mode.tap(Button::South);
    let account = "@leo:matrix.org".to_owned();
    assert_eq!(asked.borrow()[..], [Ask::Friend(account, FriendChange::Add)]);
}

#[gpui::test]
fn the_status_and_the_open_game_are_chosen_in_a_panel(cx: &mut TestAppContext) {
    let (mut mode, _) = friends("community-status", cx);
    click(mode.cx, "full-screen-you");
    assert!(mode.shows("full-screen-side-status"));
    click(mode.cx, "full-screen-status-dnd");
    let shares = |mode: &mut Mode| {
        mode.shell.read_with(mode.cx, |shell, _| {
            (shell.matrix_presence_choice(), shell.preferences.connections.matrix_sharing)
        })
    };
    let (presence, before) = shares(&mut mode);
    assert_eq!(presence, peligames_desktop::matrix::MatrixPresence::Dnd);
    click(mode.cx, "full-screen-status-game");
    assert_eq!(shares(&mut mode).1, !before);
}

#[gpui::test]
fn a_member_turns_the_look_of_the_card_with_the_controller(cx: &mut TestAppContext) {
    let (mut mode, _) = friends("community-card", cx);
    click(mode.cx, "full-screen-you");
    assert!(!mode.shows("full-screen-card-name"), "only for the members");
    click(mode.cx, "full-screen-join");
    assert!(mode.cx.opened_url().is_some_and(|page| page.ends_with("/join")));
    mode.change(|shell, _| made_up::entitle(shell, "youtube"));
    assert!(!mode.shows("full-screen-join"));
    for part in [
        "full-screen-card-name",
        "full-screen-card-frame",
        "full-screen-card-backdrop",
        "full-screen-card-seal",
    ] {
        click(mode.cx, part);
    }
    let kept = mode.shell.read_with(mode.cx, |shell, _| shell.preferences.matrix.card);
    let next = CardStyle {
        name: NameStyle::Fade,
        frame: Frame::Ring,
        backdrop: Backdrop::Night,
        seal: false,
    };
    assert_eq!(kept, Some(next));
}

#[gpui::test]
fn a_friend_who_calls_is_first_answered_in_the_panel(cx: &mut TestAppContext) {
    let (mut mode, _) = friends("community-call", cx);
    mode.change(|shell, cx| {
        shell.settle_friends(cx);
        made_up::call_from(shell, "ana");
        shell.settle_friends(cx);
        shell.settle_friends(cx);
    });
    let notices = mode.shell.read_with(mode.cx, |shell, _| {
        let calls =
            |notice: &&peligames_desktop::notifications::Notice| notice.id.starts_with("call:");
        shell.chrome_ui.store.items.iter().filter(calls).count()
    });
    assert_eq!(notices, 1, "it rings once");
}

#[gpui::test]
fn posts_are_liked_and_commented(cx: &mut TestAppContext) {
    let (mut mode, asked) = open("community-posts", cx);
    assert!(mode.shows("full-screen-community-gallery_missing"));
    mode.change(|shell, _| {
        made_up::open_gallery(
            shell,
            &[("ana", "Vista da torre", Some("Game 01")), ("jogador", "", None)],
        );
        assert_eq!(shell.gallery(), Gallery::Open);
    });
    mode.press("down");
    assert_eq!(mode.focused(), "full-screen-post-$post0");
    let likes = |mode: &mut Mode| {
        mode.shell.read_with(mode.cx, |shell, _| {
            let post = shell.posts().remove(0);
            (post.likes, post.liked, post.comments)
        })
    };
    assert_eq!(likes(&mut mode), (1, false, 1));
    mode.press("f");
    assert_eq!(likes(&mut mode), (2, true, 1));

    mode.press("enter");
    assert!(mode.shows("full-screen-side-post") && mode.shows("full-screen-post-picture"));
    assert!(mode.shows("full-screen-said-$comment") && !mode.shows("full-screen-post-delete"));
    asked.borrow_mut().clear();
    click(mode.cx, "full-screen-comment");
    mode.cx.simulate_input("quero ir f");
    mode.press("enter");
    let sent = GalleryChange::Comment { post: "$post0".into(), text: "quero ir f".into() };
    assert_eq!(asked.borrow()[..], [Ask::Change(sent)]);
    assert!(mode.shows("full-screen-side-post"), "the panel stays");
    mode.press("escape");
    mode.press("down enter");
    assert!(mode.shows("full-screen-post-delete"), "the post is of the person");
}

#[gpui::test]
fn a_post_is_written_and_a_picture_is_only_for_who_wants_it(cx: &mut TestAppContext) {
    let (mut mode, asked) = open("community-new-post", cx);
    mode.change(|shell, _| made_up::open_gallery(shell, &[]));
    let folder =
        mode.shell.read_with(mode.cx, |shell, _| shell.library_sources.home.join("Pictures"));
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbImage::new(16, 9).save(folder.join("one.png")).unwrap();
    click(mode.cx, "full-screen-community-new");
    assert!(mode.shows("full-screen-side-new_post"));
    click(mode.cx, "full-screen-post-text");
    mode.cx.simulate_input("Cheguei!");
    // The click takes the text as it is.
    click(mode.cx, "full-screen-publish");
    let text = String::from("Cheguei!");
    let post = GalleryChange::Post { text: text.clone(), files: vec![], game: None };
    assert_eq!(asked.borrow().last(), Some(&Ask::Change(post)));
    mode.settle();
    assert!(!mode.shows("full-screen-side-new_post"));

    click(mode.cx, "full-screen-community-new");
    click(mode.cx, "full-screen-post-text");
    mode.cx.simulate_input("Cheguei!");
    click(mode.cx, "full-screen-post-file");
    mode.settle();
    assert_eq!(mode.focused(), "full-screen-picture-0", "ready to be chosen");
    mode.press("escape");
    assert!(mode.shows("full-screen-side-new_post"), "back to the post");
    click(mode.cx, "full-screen-post-file");
    mode.settle();
    click(mode.cx, "full-screen-picture-0");
    assert!(mode.shows("full-screen-post-file-remove-0"));
    click(mode.cx, "full-screen-publish");
    let post = GalleryChange::Post { text, files: vec![folder.join("one.png")], game: None };
    assert_eq!(asked.borrow().last(), Some(&Ask::Change(post)));
}

#[gpui::test]
fn the_pictures_of_a_post_come_one_after_the_other(cx: &mut TestAppContext) {
    let (mut mode, _) = open("community-turns", cx);
    mode.change(|shell, _| {
        made_up::open_gallery(shell, &[("ana", "Fotos", None)]);
        made_up::more_pictures(shell, 1);
    });
    click(mode.cx, "full-screen-post-$post0");
    mode.settle();
    for place in [1, 0] {
        click(mode.cx, "full-screen-post-turn");
        mode.settle();
        let turned =
            mode.shell.read_with(mode.cx, |shell, cx| shell.full_screen.read(cx).community.turned);
        assert_eq!(turned, place);
    }
}

#[gpui::test]
fn the_game_of_a_post_is_found_by_its_name(cx: &mut TestAppContext) {
    let (mut mode, asked) = open("community-tag", cx);
    mode.change(|shell, _| {
        made_up::open_gallery(shell, &[]);
        shell.games = ["Aurora", "Zebra Racing"].map(made_up::game).into();
    });
    click(mode.cx, "full-screen-community-new");
    click(mode.cx, "full-screen-post-text");
    mode.cx.simulate_input("oi");
    click(mode.cx, "full-screen-post-search");
    mode.cx.simulate_input("zEb");
    mode.settle();
    assert!(!mode.shows("full-screen-post-game-0"), "as it is written");
    click(mode.cx, "full-screen-post-game-1");
    mode.settle();
    assert!(!mode.shows("full-screen-post-game-0"), "and after it");
    click(mode.cx, "full-screen-publish");
    let game = Some("Zebra Racing".into());
    let post = GalleryChange::Post { text: "oi".into(), files: vec![], game };
    assert_eq!(asked.borrow().last(), Some(&Ask::Change(post)));
}

#[gpui::test]
fn texts_and_videos_are_opened(cx: &mut TestAppContext) {
    let (mut mode, asked) = open("community-kinds", cx);
    mode.change(|shell, _| {
        made_up::open_gallery(shell, &[("ana", "Só um texto", None), ("bruno", "Veja", None)]);
        made_up::becomes(shell, 0, None);
        made_up::becomes(shell, 1, Some(("m.video", "video/mp4")));
    });
    let height = |mode: &mut Mode, id| mode.cx.debug_bounds(id).unwrap().size.height;
    let text = height(&mut mode, "full-screen-post-$post0");
    assert!(text < height(&mut mode, "full-screen-post-$post1"));
    click(mode.cx, "full-screen-post-$post0");
    assert!(mode.shows("full-screen-post-picture") && !mode.shows("full-screen-play"));
    mode.press("escape");
    mode.press("down enter");
    click(mode.cx, "full-screen-play");
    assert_eq!(asked.borrow().last(), Some(&Ask::Play("$post1".into())));
}

#[gpui::test]
fn the_mouse_likes_comments_and_presses_the_hints(cx: &mut TestAppContext) {
    let (mut mode, asked) = open("community-mouse", cx);
    mode.change(|shell, _| {
        made_up::open_gallery(shell, &[("ana", "Vista", None), ("jogador", "Outra", None)]);
    });
    let area = |mode: &mut Mode, id| mode.cx.debug_bounds(id).unwrap();
    let first = area(&mut mode, "full-screen-post-$post0");
    let second = area(&mut mode, "full-screen-post-$post1");
    assert!(second.top() > first.bottom() && second.left() == first.left(), "one under the other");

    asked.borrow_mut().clear();
    click(mode.cx, "full-screen-like-$post0");
    assert_eq!(asked.borrow()[..], [Ask::Like("$post0".into())]);
    assert!(!mode.shows("full-screen-side-post"), "the card under it is not pressed too");
    click(mode.cx, "full-screen-comment-$post0");
    assert!(mode.shows("full-screen-side-post"));
    mode.cx.simulate_input("lindo");
    asked.borrow_mut().clear();
    click(mode.cx, "full-screen-hint-send");
    let sent = GalleryChange::Comment { post: "$post0".into(), text: "lindo".into() };
    assert_eq!(asked.borrow()[..], [Ask::Change(sent)]);
    click(mode.cx, "full-screen-hint-close");
    assert!(!mode.shows("full-screen-side-post"));

    click(mode.cx, "full-screen-hint-options");
    assert!(mode.shows("full-screen-options"));
    click(mode.cx, "full-screen-hint-close");
    assert!(!mode.shows("full-screen-options"));
    click(mode.cx, "full-screen-key_q");
    assert!(!mode.shows("full-screen-community"), "it went to the title before");
    click(mode.cx, "full-screen-key_e");
    assert!(mode.shows("full-screen-community"));
}

#[gpui::test]
fn the_letters_on_the_screen_have_capitals(cx: &mut TestAppContext) {
    let (mut mode, _) = open("community-capitals", cx);
    mode.change(|shell, _| made_up::open_gallery(shell, &[("ana", "Vista", None)]));
    mode.press("down");
    mode.connect(&["Pad"]);
    mode.signal(Signal::Press(Button::South));
    mode.signal(Signal::Release(Button::South));
    mode.wait(400);
    click(mode.cx, "full-screen-comment");
    let mut write = |keys: &[&'static str], written: &str| {
        for key in keys {
            click(mode.cx, key);
        }
        let text =
            mode.shell.read_with(mode.cx, |shell, cx| shell.full_screen.read(cx).search.query(cx));
        assert_eq!(text, written);
    };
    let (a, case) = ("full-screen-letter-a", "full-screen-letter-case");
    write(&[a, a], "Aa");
    write(&[case, a, a], "AaAa");
    write(&[case, case, a, a], "AaAaAA");
    write(&[case, a], "AaAaAAa");
    write(&["full-screen-hint-capitals", a], "AaAaAAaA");

    // Closing them does not lose what was written, and the field is ready to open them again.
    mode.connect(&["Pad"]);
    for button in [Button::East, Button::South] {
        mode.signal(Signal::Press(button));
        mode.signal(Signal::Release(button));
        mode.wait(400);
        assert_eq!(mode.shows(LETTERS), button == Button::South);
    }
    let text =
        mode.shell.read_with(mode.cx, |shell, cx| shell.full_screen.read(cx).search.query(cx));
    assert_eq!(text, "AaAaAAaA");
}

#[gpui::test]
fn an_own_comment_is_written_again_and_deleted(cx: &mut TestAppContext) {
    let (mut mode, asked) = open("community-edit", cx);
    mode.change(|shell, _| {
        made_up::open_gallery(shell, &[("ana", "Bela vista", None)]);
        made_up::comment(shell, "jogador", "Onde");
    });
    mode.press("down enter");
    click(mode.cx, "full-screen-said-$comment-jogador");
    click(mode.cx, "full-screen-comment-edit");
    mode.cx.simulate_input("?");
    mode.press("enter");
    let comment = String::from("$comment-jogador");
    let edit = GalleryChange::Edit { comment: comment.clone(), text: "Onde?".into() };
    assert_eq!(asked.borrow().last(), Some(&Ask::Change(edit)));

    let before = asked.borrow().len();
    if !mode.shows("full-screen-comment-delete") {
        click(mode.cx, "full-screen-said-$comment-jogador");
    }
    click(mode.cx, "full-screen-comment-delete");
    assert_eq!(asked.borrow().len(), before, "the first time only asks");
    click(mode.cx, "full-screen-comment-delete");
    let delete = GalleryChange::Delete { post: comment };
    assert_eq!(asked.borrow().last(), Some(&Ask::Change(delete)));
}
