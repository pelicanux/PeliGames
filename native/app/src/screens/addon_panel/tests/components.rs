//! The card of a downloaded component in each of its states, and the progress beside a button.
use super::*;
use crate::screens::addon_panel::{
    backend::Request,
    job::{Stop, Way},
    transfer::Report,
};
use gpui::{Bounds, Entity, KeyUpEvent, Keystroke, Pixels, VisualTestContext};
use peligames_addon_kit::managed::{Activity, Component, Operation};
use std::{
    path::Path,
    time::{Duration, Instant},
};

const ID: &str = "management.tool";
const DOWNLOAD: &str = "management.tool.download.primary";
const DOWNLOAD_BUTTON: &str = "native-action-management.tool.download.primary";
const DOWNLOAD_PROGRESS: &str = "native-progress-management.tool.download.primary";
const REPAIR: &str = "management.tool.repair";
const REPAIR_PROGRESS: &str = "native-progress-management.tool.repair";
const CHECK_BUTTON: &str = "native-action-management.tool.check";
const REPAIR_BUTTON: &str = "native-action-management.tool.repair";
const REMOVE_BUTTON: &str = "native-action-management.tool.remove";
const PAGE_PROGRESS: &str = "native-page-progress";

fn card(installed: Option<&str>, latest: Option<&str>, activity: &Activity) -> Control {
    Component {
        id: ID,
        language: "pt-BR",
        title: "Tool",
        text: "What it is for.",
        installed,
        latest,
        checked: latest.map(|_| 0),
        status: activity.status(ID),
        folder: Path::new("/tmp"),
        repair_question: "Again?",
        remove_question: "Remove?",
        details: Vec::new(),
    }
    .card()
}

fn view(card: Control) -> View {
    let page = |id: &str, controls| ui::Category {
        id: id.into(),
        label: id.into(),
        hint: String::new(),
        hide_header: false,
        enabled: true,
        icon: "settings".into(),
        sections: vec![ui::Section {
            controls,
            ..Default::default()
        }],
    };
    View {
        categories: vec![page("management", vec![card]), page("other", Vec::new())],
        ..Default::default()
    }
}

fn open<'a>(
    card: Control,
    width: f32,
    cx: &'a mut TestAppContext,
) -> (std::path::PathBuf, Entity<Panel>, &'a mut VisualTestContext) {
    let mut root = None;
    let (panel, cx) = cx.add_window_view(|_, cx| {
        let (path, mut panel) = fixture(cx);
        root = Some(path);
        panel.target = peligames_addon_kit::manifest::Target::Settings;
        panel.set_test_view(view(card), "management".into());
        panel
    });
    cx.simulate_resize(size(px(width), px(700.)));
    draw(cx);
    (root.unwrap(), panel, cx)
}

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.update(|window, _| window.refresh());
    }
    cx.run_until_parked();
}

fn show(panel: &Entity<Panel>, card: Control, cx: &mut VisualTestContext) {
    panel.update(cx, |panel, _| panel.set_test_view(view(card), "management".into()));
    draw(cx);
}

fn work(panel: &Entity<Panel>, id: &str, report: Option<Report>, cx: &mut VisualTestContext) {
    panel.update(cx, |panel, _| {
        panel.request = Some(Request {
            id: Some(id.into()),
            job: true,
            started: Instant::now(),
        });
        panel.progress = None;
        if let Some(report) = report {
            let progress = panel.progress.get_or_insert_default();
            let start = Instant::now();
            let first = Report { done: 0, ..report.clone() };
            progress.update(first, start);
            progress.update(report, start + Duration::from_secs(1));
        }
    });
    draw(cx);
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is not on the screen"))
}

fn downloading() -> Report {
    Report {
        phase: "downloading".into(),
        done: 18_000_000,
        total: Some(40_000_000),
    }
}

#[gpui::test]
fn each_state_offers_what_can_be_done(cx: &mut TestAppContext) {
    let activity = Activity::default();
    let (root, panel, cx) = open(card(None, Some("2"), &activity), 1200., cx);
    bounds(cx, DOWNLOAD_BUTTON);
    bounds(cx, CHECK_BUTTON);
    for absent in [REPAIR_BUTTON, REMOVE_BUTTON, DOWNLOAD_PROGRESS, PAGE_PROGRESS] {
        assert_eq!(cx.debug_bounds(absent), None, "{absent}");
    }

    show(&panel, card(Some("1"), Some("2"), &activity), cx);
    let row = [DOWNLOAD_BUTTON, CHECK_BUTTON, REPAIR_BUTTON, REMOVE_BUTTON].map(|own| bounds(cx, own));
    assert!(row.windows(2).all(|pair| pair[0].right() < pair[1].left()));
    assert!(row.iter().all(|own| own.top() == row[0].top()));

    // Up to date: nothing to press but the secondary actions, in the same order.
    show(&panel, card(Some("2"), Some("2"), &activity), cx);
    assert_eq!(cx.debug_bounds(DOWNLOAD_BUTTON), None);
    let others = [CHECK_BUTTON, REPAIR_BUTTON, REMOVE_BUTTON].map(|own| bounds(cx, own));
    assert!(others.windows(2).all(|pair| pair[0].right() < pair[1].left()));

    // The question goes below, without covering the other buttons.
    panel.update(cx, |panel, _| panel.confirmation = Some(format!("{ID}.repair")));
    draw(cx);
    let [check, repair, remove] = [CHECK_BUTTON, REPAIR_BUTTON, REMOVE_BUTTON].map(|own| bounds(cx, own));
    assert!(
        remove.top() == check.top() && repair.top() > check.bottom(),
        "{check:?} {repair:?} {remove:?}"
    );
    panel.update(cx, |panel, _| panel.confirmation = None);

    // Without a network nothing disappears, and the first download is still possible.
    activity.begin(&[ID], Operation::Check).finish(Err(String::new()));
    show(&panel, card(None, None, &activity), cx);
    bounds(cx, DOWNLOAD_BUTTON);

    let reason = Err("No space.".into());
    activity.begin(&[ID], Operation::Download).finish(reason);
    show(&panel, card(None, Some("2"), &activity), cx);
    bounds(cx, DOWNLOAD_BUTTON);
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn a_narrow_page_breaks_the_row_of_buttons(cx: &mut TestAppContext) {
    let activity = Activity::default();
    let (root, _, cx) = open(card(Some("1"), Some("2"), &activity), 420., cx);
    let row = [DOWNLOAD_BUTTON, CHECK_BUTTON, REPAIR_BUTTON, REMOVE_BUTTON].map(|own| bounds(cx, own));
    let panel = bounds(cx, "native-addon-panel");
    assert!(row.iter().all(|own| own.right() < panel.right()));
    for (index, own) in row.iter().enumerate() {
        assert!(row[..index].iter().all(|before| !before.intersects(own)));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn the_button_that_was_pressed_shows_the_progress(cx: &mut TestAppContext) {
    let activity = Activity::default();
    for width in [420., 1100.] {
        let (root, panel, cx) = open(card(Some("1"), Some("2"), &activity), width, cx);
        let idle = bounds(cx, REPAIR_BUTTON);
        work(&panel, REPAIR, None, cx);
        let first = bounds(cx, REPAIR_PROGRESS);
        assert!(first.size.width >= idle.size.width && first.size.height == idle.size.height);
        // The numbers change and nothing moves.
        for (done, total) in [(0, 40_000_000), (3_999, 40_000_000), (18_000_000, 40_000_000), (1, 1)] {
            let report = Report { phase: "downloading".into(), done, total: Some(total) };
            work(&panel, REPAIR, Some(report), cx);
            assert_eq!(bounds(cx, REPAIR_PROGRESS), first);
        }
        assert_eq!(cx.debug_bounds(PAGE_PROGRESS), None);

        // On another page the button is not there: the end of the page says it.
        panel.update(cx, |panel, _| panel.category = "other".into());
        draw(cx);
        assert_eq!(cx.debug_bounds(REPAIR_PROGRESS), None);
        bounds(cx, PAGE_PROGRESS);

        panel.update(cx, |panel, _| {
            panel.category = "management".into();
            panel.request = None;
        });
        draw(cx);
        assert_eq!(cx.debug_bounds(REPAIR_PROGRESS), None);
        assert_eq!(cx.debug_bounds(PAGE_PROGRESS), None);
        assert_eq!(bounds(cx, REPAIR_BUTTON), idle);
        std::fs::remove_dir_all(root).unwrap();
    }
}

fn text(panel: &Entity<Panel>, id: &str, cx: &mut VisualTestContext) -> String {
    draw(cx);
    panel.update(cx, |panel, _| panel.working_text(id))
}

#[gpui::test]
fn a_job_that_can_be_stopped_says_so_under_the_mouse_and_with_the_focus(cx: &mut TestAppContext) {
    let activity = Activity::default();
    let (root, panel, cx) = open(card(None, Some("2"), &activity), 900., cx);
    let modifiers = Modifiers::default();
    let button = bounds(cx, DOWNLOAD_BUTTON).center();
    let away = point(px(5.), px(5.));
    let progress = "45% · 18,0 MB/s";
    panel.update(cx, |panel, _| panel.context.language = "pt-BR".into());
    let begin = |cx: &mut VisualTestContext, stop: Option<Way>| {
        cx.simulate_mouse_move(away, None, modifiers);
        work(&panel, DOWNLOAD, Some(downloading()), cx);
        panel.update(cx, |panel, _| panel.stop = stop.map_or(Stop::Unavailable, Stop::Possible));
        draw(cx);
    };

    // A service that does not offer it: there is no "Cancel", and a click does nothing.
    begin(cx, None);
    cx.simulate_mouse_move(button, None, modifiers);
    assert_eq!(text(&panel, DOWNLOAD, cx), progress);
    cx.simulate_click(button, modifiers);
    panel.read_with(cx, |panel, _| assert_eq!(panel.stop, Stop::Unavailable));

    let way = Way::Action("management.tool.cancel".into());
    begin(cx, Some(way.clone()));
    assert_eq!(text(&panel, DOWNLOAD, cx), progress);
    cx.simulate_mouse_move(button, None, modifiers);
    assert_eq!(text(&panel, DOWNLOAD, cx), "Cancelar");
    cx.simulate_click(button, modifiers);
    assert_eq!(text(&panel, DOWNLOAD, cx), "Cancelando…");
    panel.read_with(cx, |panel, _| {
        assert_eq!(panel.stop, Stop::Asked("management.tool.cancel".into()));
    });

    // With the keyboard.
    begin(cx, Some(way.clone()));
    cx.update(|window, _| window.focus_next());
    assert_eq!(text(&panel, DOWNLOAD, cx), "Cancelar");
    let keystroke = Keystroke::parse("enter").unwrap();
    cx.simulate_event(KeyUpEvent { keystroke });
    assert_eq!(text(&panel, DOWNLOAD, cx), "Cancelando…");

    // The mouse is still where it pressed "Download": a second click does not cancel.
    panel.update(cx, |panel, _| {
        panel.request = None;
        panel.stop = Stop::Unavailable;
    });
    draw(cx);
    cx.update(|window, _| window.blur());
    cx.simulate_mouse_move(button, None, modifiers);
    panel.update(cx, |panel, _| panel.pointer.request_started(Some(DOWNLOAD)));
    work(&panel, DOWNLOAD, Some(downloading()), cx);
    panel.update(cx, |panel, _| panel.stop = Stop::Possible(way));
    cx.simulate_mouse_move(button + point(px(1.), px(0.)), None, modifiers);
    assert_eq!(text(&panel, DOWNLOAD, cx), progress);
    cx.simulate_click(button, modifiers);
    assert_eq!(text(&panel, DOWNLOAD, cx), progress);
    cx.simulate_mouse_move(away, None, modifiers);
    cx.simulate_mouse_move(button, None, modifiers);
    assert_eq!(text(&panel, DOWNLOAD, cx), "Cancelar");
    std::fs::remove_dir_all(root).unwrap();
}

/// Packages that do not use the card of the kit gain the progress too.
#[gpui::test]
fn any_button_that_starts_a_job_shows_its_progress(cx: &mut TestAppContext) {
    let button = Control::Button {
        id: "get".into(),
        label: "Get".into(),
        enabled: true,
        danger: false,
        confirmation: None,
    };
    let row = Control::SettingRow {
        label: "Newest version".into(),
        hint: String::new(),
        reorder: None,
        marker: None,
        icon: String::new(),
        controls: vec![button],
    };
    let (root, panel, cx) = open(row, 700., cx);
    work(&panel, "get", Some(downloading()), cx);
    let progress = bounds(cx, "native-progress-get");
    assert!(progress.right() <= bounds(cx, "native-addon-panel").right());

    // An ordinary action, such as a switch, has none.
    panel.update(cx, |panel, _| panel.request.as_mut().unwrap().job = false);
    draw(cx);
    assert_eq!(cx.debug_bounds("native-progress-get"), None);
    std::fs::remove_dir_all(root).unwrap();
}

/// A list of transfers has no job in the panel: each card stops its own.
#[gpui::test]
fn a_transfer_of_a_list_shows_its_progress_in_the_button_that_stops_it(cx: &mut TestAppContext) {
    let card = Control::StatusCard {
        icon: "download".into(),
        tone: ui::StatusTone::Accent,
        title: "sound.zip".into(),
        subtitle: "Downloading".into(),
        body: vec![Control::Progress {
            label: "100.4 MB / 2.33 GB".into(),
            detail: "4% · 3.2 MB/s".into(),
            current: 4,
            total: 100,
        }],
        actions: vec![Control::Button {
            id: "dl.cancel.a".into(),
            label: "Cancel".into(),
            enabled: true,
            danger: true,
            confirmation: None,
        }],
    };
    let (root, panel, cx) = open(card, 700., cx);
    draw(cx);
    let button = bounds(cx, "native-progress-dl.cancel.a");
    assert_eq!(cx.debug_bounds("native-action-dl.cancel.a"), None);
    let place = |cx: &mut VisualTestContext| bounds(cx, "native-progress-dl.cancel.a").center();
    cx.simulate_mouse_move(button.center(), None, Modifiers::default());
    draw(cx);
    assert_eq!(place(cx), button.center(), "the button stays while its text changes");
    // Another request is running, so that the action waits where it can be seen.
    work(&panel, "other", None, cx);
    cx.simulate_click(button.center(), Modifiers::default());
    panel.read_with(cx, |panel, _| assert!(panel.action_pending("dl.cancel.a")));
    std::fs::remove_dir_all(root).unwrap();
}

/// The numbers of a list form a column, whatever each row has at its end.
#[gpui::test]
fn rows_of_a_list_have_one_height_and_aligned_numbers(cx: &mut TestAppContext) {
    let row = |number: &str, action| Control::Item {
        badge: Some(number.into()),
        leading: Vec::new(),
        title: "Mod".into(),
        subtitle: "1.0".into(),
        accent: None,
        actions: vec![action],
        reorder: None,
    };
    let button = Control::Button {
        id: "install".into(),
        label: "Install".into(),
        enabled: true,
        danger: false,
        confirmation: None,
    };
    let switch = serde_json::from_value(serde_json::json!({
        "kind": "switch", "id": "on", "label": "", "hint": "", "checked": true, "enabled": true, "on": "", "off": "",
    }))
    .unwrap();
    let list = Control::ScrollList {
        id: "mods".into(),
        max_height: 400,
        items: vec![row("1", button.clone()), row("2", switch), row("3", button)],
    };
    let (root, _, cx) = open(list, 700., cx);
    let [one, two, three] =
        ["native-item-badge-1", "native-item-badge-2", "native-item-badge-3"].map(|id| bounds(cx, id));
    assert_eq!((one.left(), one.size), (two.left(), two.size));
    assert_eq!(two.top() - one.top(), three.top() - two.top());
    std::fs::remove_dir_all(root).unwrap();
}
