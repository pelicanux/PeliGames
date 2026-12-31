use crate::{
    navigation::Route,
    screens::{
        appimage::tests::{Computer, launcher},
        welcome::captures::{conversation, converse},
    },
    state::Shell,
};
use gpui::{
    Bounds, Entity, Modifiers, Pixels, ScrollDelta, ScrollWheelEvent, TestAppContext,
    VisualTestContext, point, px,
};
use peligames_desktop::matrix::{ROOM, SyncResult, TimelineItem};
use std::ops::Range;

/// Messages with these numbers, each one with a height of its own.
fn said(numbers: Range<usize>) -> SyncResult {
    let mut sync = conversation();
    let events = &mut sync.joined[0].timeline_events;
    let Some(TimelineItem::Message(first)) = events.first().cloned() else {
        unreachable!()
    };
    *events = numbers
        .map(|number| {
            let mut message = first.clone();
            message.id = format!("$said{number}");
            message.ts += number as i64 * 3_600_000;
            message.body = "Uma linha que ocupa bastante espaço. ".repeat(1 + number % 7 * 3);
            TimelineItem::Message(message)
        })
        .collect();
    sync
}

/// Where the messages with these numbers are, of the ones that are drawn.
fn places(numbers: Range<usize>, cx: &mut VisualTestContext) -> Vec<(usize, Bounds<Pixels>)> {
    let place = |number| {
        let selector: &'static str = format!("matrix-message-$said{number}").leak();
        cx.debug_bounds(selector).map(|bounds| (number, bounds))
    };
    numbers.filter_map(place).collect()
}

fn wheel(distance: f32, cx: &mut VisualTestContext) {
    let position = cx
        .debug_bounds("matrix-terminal-messages")
        .unwrap()
        .center();
    cx.simulate_event(ScrollWheelEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(distance))),
        modifiers: Modifiers::default(),
        ..Default::default()
    });
}

fn at_the_end(newest: usize, cx: &mut VisualTestContext) -> bool {
    let room = cx.debug_bounds("matrix-terminal-messages").unwrap();
    let last = places(newest..newest + 1, cx);
    last.first()
        .is_some_and(|(_, last)| (room.bottom() - last.bottom() - px(14.)).abs() < px(1.))
}

fn open<'a>(
    name: &str,
    cx: &'a mut TestAppContext,
) -> (impl Drop, Entity<Shell>, &'a mut VisualTestContext) {
    let (profile, shell, _, cx) = launcher(name, Computer::default(), cx);
    shell.update(cx, |shell, cx| {
        converse(shell, said(100..400));
        shell.route = Route::Community;
        cx.notify();
    });
    cx.run_until_parked();
    (profile, shell, cx)
}

#[gpui::test]
fn a_long_conversation_draws_only_what_is_in_sight(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = open("timeline-sight", cx);
    assert!(at_the_end(399, cx));
    let shown = places(100..400, cx);
    assert!(shown.len() < 20, "{}", shown.len());

    // Going up, they follow one another without a gap until the first one.
    let mut top = shown[0].0;
    while top > 100 {
        wheel(250., cx);
        let shown = places(100..400, cx);
        let room = cx.debug_bounds("matrix-terminal-messages").unwrap();
        for pair in shown.windows(2) {
            assert_eq!(pair[0].0 + 1, pair[1].0);
            assert!((pair[1].1.top() - pair[0].1.bottom() - px(10.)).abs() < px(1.));
        }
        assert!(shown[shown.len() - 1].1.bottom() + px(14.) >= room.bottom() - px(10.));
        assert!(shown[0].0 <= top);
        top = shown[0].0;
        if top == 100 {
            break;
        }
    }
    // What arrives is seen, as it was before.
    shell.update(cx, |shell, cx| {
        shell.community.apply_sync_result(said(400..401));
        cx.notify();
    });
    cx.run_until_parked();
    assert!(at_the_end(400, cx));
}

#[gpui::test]
fn what_came_before_does_not_move_what_is_read(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = open("timeline-older", cx);
    wheel(900., cx);
    let before = places(100..400, cx);
    shell.update(cx, |shell, cx| {
        let TimelineItem::Message(first) = said(0..1).joined[0].timeline_events.remove(0) else {
            unreachable!()
        };
        let room = shell.community.channels.rooms.get_mut(ROOM).unwrap();
        room.messages.insert(0, first);
        room.prev_batch = Some("more".into());
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(places(100..400, cx), before);

    // All the way up, the button that brings more is there.
    for _ in 0..400 {
        wheel(600., cx);
    }
    assert_eq!(places(0..1, cx).len(), 1);
    assert!(cx.debug_bounds("matrix-load-older").is_some());
}
