use crate::{
    screens::{
        appimage::tests::{Computer, launcher},
        community::call::state::VoicePhase,
    },
    state::Shell,
};
use gpui::{Entity, TestAppContext, VisualTestContext};
use std::{cell::Cell, rc::Rc, time::Duration};

fn wait(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
}

fn has_picture(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
    shell.read_with(cx, |shell, _| shell.community.sharing.stage_image.is_some())
}

#[gpui::test]
fn the_window_is_drawn_once_for_each_frame_of_a_shared_screen(cx: &mut TestAppContext) {
    let (_profile, shell, _, cx) = launcher("shared-screen", Computer::default(), cx);
    let slot = shell.read_with(cx, |shell, _| shell.services.matrix_stage_slot());
    slot.reset();
    shell.update(cx, |shell, cx| {
        shell.community.call.voice_phase = VoicePhase::Connected;
        shell.community.sharing.watching = Some("@ana:example.org:device".into());
        cx.notify();
    });
    wait(cx);
    let drawn = Rc::new(Cell::new(0));
    let _watch = cx.update(|_, cx| {
        let drawn = drawn.clone();
        cx.observe(&shell, move |_, _| drawn.set(drawn.get() + 1))
    });
    wait(cx);
    assert_eq!((drawn.get(), has_picture(&shell, cx)), (0, false));

    for frame in 1..=3 {
        slot.push_bgra(2, 2, vec![0; 16]);
        wait(cx);
        assert_eq!((drawn.get(), has_picture(&shell, cx)), (frame, true));
    }

    slot.reset();
    wait(cx);
    wait(cx);
    assert_eq!((drawn.get(), has_picture(&shell, cx)), (4, false));
}
