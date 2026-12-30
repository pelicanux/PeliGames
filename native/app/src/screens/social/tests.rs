//! The panel of the community in the window.
use super::{Event, Social, View, compose::Draft};
use crate::{
    screens::{
        appimage::tests::{Computer, Profile, click, launcher},
        community::{gallery::GalleryChange, made_up},
        titlebar,
    },
    state::Shell,
};
use gpui::{Context, Entity, TestAppContext, VisualTestContext, px};
use peligames_desktop::{connections::Service, dock::Position};
use std::{cell::RefCell, path::PathBuf, rc::Rc};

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

    let soon = std::time::SystemTime::now() + std::time::Duration::from_secs(600);
    let soon = soon.duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    window.shell.update(window.cx, |shell, cx| {
        let card = &mut shell.connections.cards[Service::Discord.index()];
        card.expires = Some(soon);
        card.benefit = Some("owner".into());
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

    assert!(!window.shows("social-rewrite-$comment"), "it is of someone else");
    window.click("social-rewrite-$comment-jogador");
    window.cx.simulate_input("!");
    window.press("enter");
    let comment = String::from("$comment-jogador");
    let again = GalleryChange::Edit { comment: comment.clone(), text: "Onde fica?!".into() };
    assert_eq!(window.last(), Some(Event::Change(again)));
    assert!(!window.shows("social-edit"));

    let asked = window.asked.borrow().len();
    window.click("social-erase-$comment-jogador");
    assert_eq!(window.asked.borrow().len(), asked, "the first time only asks");
    window.click("social-erase-$comment-jogador");
    assert_eq!(window.last(), Some(Event::Change(GalleryChange::Delete { post: comment })));
}

#[gpui::test]
fn a_chosen_picture_is_described_and_posted(cx: &mut TestAppContext) {
    let mut window = window("social-compose", cx);
    window.click("social");
    let picture = PathBuf::from("/fixture/print.png");
    window.social(|social, cx| social.compose(picture.clone(), cx));
    assert!(window.shows("social-publish") && !window.shows("social-post"));
    window.press("escape");
    assert!(!window.shows("social-publish") && window.shows(PANEL), "one step at a time");

    window.social(|social, cx| {
        social.compose(picture.clone(), cx);
        if let View::Compose(Draft { game, .. }) = &mut social.view {
            *game = Some("Game 01".into());
        }
    });
    window.click("social-caption");
    window.cx.simulate_input("Cheguei");
    window.click("social-publish");
    let (caption, game) = ("Cheguei".into(), Some("Game 01".into()));
    let post = GalleryChange::Post { picture, caption, game };
    assert_eq!(window.last(), Some(Event::Change(post)));
    assert!(window.shows("social-post"), "back to the posts");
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
    window.click("social-back");
    assert!(window.shows("social-post"));
}

#[gpui::test]
fn the_picture_opens_whole_and_escape_leaves_only_it(cx: &mut TestAppContext) {
    let mut window = window("social-picture", cx);
    window.click("social");
    window.click("social-open-$post0");
    assert!(window.shows("social-picture"));
    window.press("escape");
    assert!(!window.shows("social-picture") && window.shows(PANEL));
}

#[gpui::test]
fn without_an_account_the_panel_leads_to_where_it_is_connected(cx: &mut TestAppContext) {
    let mut window = window("social-connect", cx);
    window.shell.update(window.cx, |shell, _| {
        shell.community.session.ready = false;
        shell.community.session.user_id = None;
    });
    window.click("social");
    assert!(!window.shows("social-post"));
    window.click("social-action");
    assert_eq!(window.last(), Some(Event::Connect));
    assert!(!window.shows(PANEL));
    let route = window.shell.read_with(window.cx, |shell, _| shell.route.clone());
    assert!(matches!(route, crate::navigation::Route::Community));
}
