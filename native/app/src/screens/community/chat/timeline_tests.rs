use crate::{
    navigation::Route,
    screens::{
        appimage::tests::{Computer, launcher},
        community::media::state::decode_render_image,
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

#[gpui::test]
fn the_bar_of_the_conversation_is_dragged(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = open("timeline-bar", cx);
    let bar = cx.debug_bounds("matrix-messages-scrollbar").unwrap();
    let room = cx.debug_bounds("matrix-terminal-messages").unwrap();
    assert!(room.contains(&bar.center()), "{bar:?} in {room:?}");
    shell.update(cx, |shell, cx| {
        let height = f32::from(room.size.height);
        shell.community.chat.timeline.drag(height, -height);
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(places(100..101, cx).len(), 1, "the first message is at the top");
}

#[gpui::test]
fn a_picture_of_the_chat_opens_over_the_conversation_and_then_in_the_whole_screen(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = open("timeline-picture", cx);
    shell.update(cx, |shell, cx| {
        let mut sync = said(400..401);
        let Some(TimelineItem::Message(sent)) = sync.joined[0].timeline_events.first_mut() else {
            unreachable!()
        };
        (sent.msgtype, sent.url) = ("m.image".into(), Some("mxc://example.org/foto".into()));
        shell.community.apply_sync_result(sync);
        let mut file = std::io::Cursor::new(vec![]);
        image::RgbImage::new(64, 36).write_to(&mut file, image::ImageFormat::Png).unwrap();
        let picture = decode_render_image(file.get_ref()).unwrap();
        shell.community.media.arrived("mxc://example.org/foto", picture);
        cx.notify();
    });
    cx.run_until_parked();
    let press = |cx: &mut VisualTestContext, name: &'static str| {
        let place = cx.debug_bounds(name).unwrap().center();
        cx.simulate_click(place, Modifiers::default());
        cx.run_until_parked();
    };
    // In the conversation there is no empty space around it.
    let picture = cx.debug_bounds("matrix-picture-$said400").unwrap().size;
    assert!(picture.width == px(64.) && picture.height < px(42.), "{picture:?}");
    press(cx, "matrix-picture-$said400");
    let chat = cx.debug_bounds("matrix-chat").unwrap();
    assert_eq!(cx.debug_bounds("matrix-picture-open"), Some(chat));
    assert!(cx.debug_bounds("social-viewer").is_none());
    press(cx, "matrix-picture-whole");
    assert!(cx.debug_bounds("social-viewer").is_some());
    assert!(cx.debug_bounds("matrix-picture-open").is_none());
    for shown in [true, false] {
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(cx.debug_bounds("social-viewer").is_none());
        assert_eq!(cx.debug_bounds("matrix-picture-open").is_some(), shown);
    }
    press(cx, "matrix-picture-$said400");
    press(cx, "matrix-picture-open");
    assert!(cx.debug_bounds("matrix-picture-open").is_none());
}

#[gpui::test]
fn files_are_dropped_and_pasted_in_the_chat(cx: &mut TestAppContext) {
    cx.update(crate::widgets::input::init);
    let (_profile, shell, cx) = open("timeline-files", cx);
    let root = shell.read_with(cx, |shell, _| shell.services.root().to_owned());
    let files = ["foto da tela.png", "notas.txt"].map(|name| root.join(name));
    files.iter().for_each(|file| std::fs::write(file, "x").unwrap());
    let chosen = |cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, _| shell.community.chat.files.clone())
    };

    let position = cx.debug_bounds("matrix-terminal-messages").unwrap().center();
    let paths = gpui::ExternalPaths(files.iter().cloned().collect());
    cx.simulate_event(gpui::FileDropEvent::Entered { position, paths });
    cx.simulate_event(gpui::FileDropEvent::Submit { position });
    cx.run_until_parked();
    assert_eq!(chosen(cx), files);
    assert!(cx.debug_bounds("matrix-files").is_some());
    shell.read_with(cx, |shell, _| {
        assert!(shell.drop_import.is_none(), "it is not a game to install");
    });

    // The field has the focus for what comes next.
    let picture = gpui::Image::from_bytes(gpui::ImageFormat::Png, vec![1, 2, 3]);
    cx.write_to_clipboard(gpui::ClipboardItem::new_image(&picture));
    cx.simulate_keystrokes("ctrl-v");
    cx.run_until_parked();
    assert_eq!(std::fs::read(&chosen(cx)[2]).unwrap(), [1, 2, 3]);
    let first = cx.debug_bounds("matrix-file-remove-0").unwrap().center();
    cx.simulate_click(first, Modifiers::default());
    assert_eq!(chosen(cx).len(), 2);

    // They go without a text, and what was chosen for a room does not go to another one.
    cx.simulate_keystrokes("enter");
    assert!(chosen(cx).is_empty());
    shell.update(cx, |shell, cx| {
        shell.add_matrix_files(files.to_vec(), cx);
        shell.community.select_room("!outra:example.org");
    });
    assert!(chosen(cx).is_empty());
}
