//! The voice rooms that anyone opens and that end when everybody leaves.
use super::*;
use crate::{navigation::Route, screens::community::call::VoicePhase};
use peligames_desktop::matrix::{Notice, ROOM, TemporaryNews};

const MINE: &str = "!papo:example.org";
const ANAS: &str = "!sala-ana:example.org";

impl Window<'_> {
    fn call(&mut self) -> Option<String> {
        self.shell.read_with(self.cx, |shell, _| {
            let call = &shell.community.call;
            call.voice_room.clone().filter(|_| call.voice_phase == VoicePhase::Connected)
        })
    }

    fn rooms(&mut self) -> Vec<(String, Vec<String>)> {
        self.shell.read_with(self.cx, |shell, _| {
            shell.temporary_rooms().into_iter().map(|room| (room.name, room.people)).collect()
        })
    }

    fn change(&mut self, change: impl FnOnce(&mut Shell, &mut Context<Shell>)) {
        self.shell.update(self.cx, |shell, cx| {
            change(shell, cx);
            cx.notify();
        });
        self.cx.run_until_parked();
    }
}

#[gpui::test]
fn a_room_is_entered_when_it_is_opened_and_ends_when_the_last_one_leaves(cx: &mut TestAppContext) {
    let mut window = window("social-room-mine", cx);
    window.click("social");
    window.click("social-new-room");
    window.press("enter");
    assert!(window.call().is_none(), "it needs a name");
    window.cx.simulate_input("Papo de sexta");
    window.press("enter");

    assert_eq!(window.last(), Some(Event::OpenRoom("Papo de sexta".into())));
    assert_eq!(window.call().as_deref(), Some(MINE));
    let me = made_up::user("jogador");
    assert_eq!(window.rooms(), [("Papo de sexta".into(), vec![me])]);
    assert!(!window.shows("social-room-name") && !window.shows("social-new-room"));

    window.click("social-leave-room");
    assert!(window.call().is_none() && window.rooms().is_empty());
    assert!(window.shows("social-new-room"));
    window.shell.read_with(window.cx, |shell, _| {
        assert!(!shell.community.channels.rooms.contains_key(MINE));
        assert_ne!(shell.community.channels.selected_room, MINE);
    });
}

#[gpui::test]
fn the_room_of_someone_else_stays_when_this_person_leaves(cx: &mut TestAppContext) {
    let mut window = window("social-room-other", cx);
    window.change(|shell, _| {
        made_up::voice_room(shell, "ana", "Caçada");
    });
    window.click("social");
    assert!(!window.shows("social-close-!sala-ana:example.org"), "it is of someone else");
    window.click("social-enter-!sala-ana:example.org");
    assert_eq!(window.call().as_deref(), Some(ANAS));
    let [me, ana, bruno] = ["jogador", "ana", "bruno"].map(made_up::user);
    assert_eq!(window.rooms(), [("Caçada".into(), vec![me.clone(), ana.clone()])]);
    // Bruno enters, as the sync tells.
    window.change(|shell, _| {
        let room = shell.community.channels.rooms.get_mut(ANAS).unwrap();
        room.members.extend(["ana", "bruno"].map(made_up::user));
        room.call_members = ["ana", "bruno"].map(made_up::call_entry).into();
    });
    let both = vec![me, ana.clone(), bruno.clone()];
    assert_eq!(window.rooms(), [("Caçada".into(), both)]);
    window.click("social-leave-room");
    assert_eq!(window.rooms(), [("Caçada".into(), vec![ana, bruno])]);
}

#[gpui::test]
fn who_is_in_a_room_that_was_closed_leaves_it(cx: &mut TestAppContext) {
    let mut window = window("social-room-closed", cx);
    window.change(|shell, cx| {
        let room = made_up::voice_room(shell, "ana", "Caçada");
        shell.enter_temporary_room(room, cx);
    });
    assert_eq!(window.call().as_deref(), Some(ANAS));
    window.change(|shell, cx| {
        let notice = Notice { place: ROOM.into(), event: "$sala-ana".into() };
        let news = TemporaryNews { withdrawn: vec![notice], ..Default::default() };
        shell.community.temporary.apply(news);
        shell.settle_temporary_rooms(cx);
    });
    assert!(window.call().is_none() && window.rooms().is_empty());
}

#[gpui::test]
fn who_rules_the_community_closes_any_room(cx: &mut TestAppContext) {
    let mut window = window("social-room-admin", cx);
    window.change(|shell, _| {
        made_up::voice_room(shell, "ana", "Caçada");
        shell.community.channels.rooms.get_mut(ROOM).unwrap().info.my_power = 100;
    });
    window.click("social");
    window.click("social-close-!sala-ana:example.org");
    assert_eq!(window.rooms().len(), 1, "the first time only asks");
    window.click("social-close-!sala-ana:example.org");
    assert!(window.rooms().is_empty());
}

#[gpui::test]
fn the_channels_of_the_community_have_the_rooms_too(cx: &mut TestAppContext) {
    let mut window = window("social-room-sidebar", cx);
    window.change(|shell, cx| shell.navigate(Route::Community, cx));
    window.click("matrix-add-temporary-room");
    window.cx.simulate_input("Papo");
    window.click("matrix-create-channel-submit");
    assert_eq!(window.call().as_deref(), Some(MINE));
    window.shell.read_with(window.cx, |shell, _| {
        assert_eq!(shell.community.channels.selected_room, MINE);
        assert!(!shell.community.channels.naming_temporary);
    });
    assert!(!window.shows("matrix-stage-open-chat"), "it is only for voice");
    window.click("matrix-close-temporary-0");
    window.click("matrix-confirm-delete-channel");
    assert!(window.call().is_none() && window.rooms().is_empty());
}
