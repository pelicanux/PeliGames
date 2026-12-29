//! The cover in focus is lifted by the keys and by the mouse. No graphics card draws it here.
use super::*;
use crate::scene_bridge::CoverSurface;
use gpui::{Modifiers, point};
use peligames_scene::CoverPose;

/// The game that is lifted and where it leans to.
fn lifted(mode: &mut Mode) -> Option<(String, CoverPose)> {
    mode.settle();
    mode.shell.read_with(mode.cx, |shell, _| {
        let index = shell.scene.hovered?;
        assert!(shell.scene.surface == CoverSurface::FullScreen);
        Some((shell.games[index].info.name.clone(), shell.scene.target_pose))
    })
}

fn name(mode: &mut Mode) -> Option<String> {
    lifted(mode).map(|(name, _)| name)
}

fn open<'a>(test: &str, played: usize, cx: &'a mut TestAppContext) -> Mode<'a> {
    let mut mode = Mode::open(test, games(8, played), cx);
    mode.change(|shell, _| {
        shell.preferences.reduce_motion = false;
        shell.preferences.cover_tilt = true;
        // Holds the drawing.
        shell.scene.in_flight = true;
    });
    mode
}

#[gpui::test]
fn the_cover_in_focus_is_lifted_and_leans_to_the_mouse(cx: &mut TestAppContext) {
    let mut mode = open("full-screen-lift", 0, cx);
    let (first, rest) = lifted(&mut mode).expect("without a mouse too");
    assert_eq!(first, "Game 00");
    mode.press("right");
    assert_eq!(lifted(&mut mode), Some(("Game 01".into(), rest)));

    let cover = mode.cx.debug_bounds("cover:PeliGames:/fixture/3").unwrap();
    let mouse = cover.origin + point(cover.size.width * 0.1, cover.size.height * 0.9);
    mode.cx.simulate_mouse_move(mouse, None, Modifiers::default());
    let (pointed, pose) = lifted(&mut mode).unwrap();
    assert_eq!(pointed, "Game 03");
    assert!(pose.horizontal < 0. && pose.vertical > 0., "{pose:?}");
    mode.press("left");
    assert_eq!(lifted(&mut mode), Some(("Game 02".into(), rest)), "the keys leave the mouse");
}

#[gpui::test]
fn nothing_is_lifted_under_a_layer_nor_outside_the_covers(cx: &mut TestAppContext) {
    let mut mode = open("full-screen-lift-layers", 2, cx);
    assert_eq!(name(&mut mode), None, "the games played last already grow");
    mode.press("down");
    let below = name(&mut mode);
    assert!(below.is_some());
    for (over, back) in [("f10", "escape"), ("escape", "escape"), ("enter", "escape")] {
        mode.press(over);
        assert_eq!(name(&mut mode), None, "{over}");
        mode.press(back);
        assert_eq!(name(&mut mode), below);
    }
    mode.change(|shell, _| shell.preferences.cover_tilt = false);
    mode.press("right");
    assert_ne!(name(&mut mode), Some("Game 03".into()), "the preference of the covers holds here");
    mode.press("f11");
    mode.shell.read_with(mode.cx, |shell, _| assert!(shell.scene.active.is_none()));
}

#[gpui::test]
fn the_right_stick_leans_the_cover_until_it_is_let_go(cx: &mut TestAppContext) {
    use peligames_desktop::gamepad::{Signal, Stick, Sticks};
    let mut mode = open("full-screen-lift-stick", 0, cx);
    let (first, rest) = lifted(&mut mode).unwrap();
    let push = |x, y| Signal::Sticks(Sticks { right: Stick { x, y }, ..Default::default() });
    mode.connect(&["Pad"]);
    mode.signal(push(-1., 0.8));
    let (leaned, pose) = lifted(&mut mode).unwrap();
    assert!(leaned == first && pose.horizontal < 0. && pose.vertical > 0., "{pose:?}");
    mode.signal(push(0., 0.));
    assert_eq!(lifted(&mut mode), Some((first, rest)));
}
