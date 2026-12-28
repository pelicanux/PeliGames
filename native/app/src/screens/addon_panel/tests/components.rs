//! The card of a downloaded component in each of its states, and the progress beside a button.
use super::*;
use crate::screens::addon_panel::{backend::Request, transfer::Report};
use gpui::{Bounds, Entity, Pixels, VisualTestContext};
use peligames_addon_kit::managed::{Activity, Component, Operation};
use std::{
    path::Path,
    time::{Duration, Instant},
};

const ID: &str = "management.tool";
const DOWNLOAD: &str = "management.tool.download.primary";
const DOWNLOAD_BUTTON: &str = "native-action-management.tool.download.primary";
const DOWNLOAD_PROGRESS: &str = "native-progress-management.tool.download.primary";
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

fn is_beside(progress: Bounds<Pixels>, button: Bounds<Pixels>) -> bool {
    let gap = progress.left() - button.right();
    gap > px(0.) && gap < px(24.) && (progress.center().y - button.center().y).abs() < px(4.)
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
    let (root, panel, cx) = open(card(None, Some("2"), &activity), 900., cx);
    bounds(cx, DOWNLOAD_BUTTON);
    bounds(cx, CHECK_BUTTON);
    for absent in [REPAIR_BUTTON, REMOVE_BUTTON, DOWNLOAD_PROGRESS, PAGE_PROGRESS] {
        assert_eq!(cx.debug_bounds(absent), None, "{absent}");
    }

    show(&panel, card(Some("1"), Some("2"), &activity), cx);
    let update = bounds(cx, DOWNLOAD_BUTTON);
    let others = [CHECK_BUTTON, REPAIR_BUTTON, REMOVE_BUTTON].map(|own| bounds(cx, own));
    assert!(others.iter().all(|own| own.top() > update.bottom()));
    assert!(others.windows(2).all(|pair| pair[0].right() < pair[1].left()));

    // Up to date: nothing to press but the secondary actions, in the same order.
    show(&panel, card(Some("2"), Some("2"), &activity), cx);
    assert_eq!(cx.debug_bounds(DOWNLOAD_BUTTON), None);
    let same = [CHECK_BUTTON, REPAIR_BUTTON, REMOVE_BUTTON].map(|own| bounds(cx, own));
    assert!(same.iter().zip(&others).all(|(now, before)| now.left() == before.left()));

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
fn progress_is_beside_the_button_that_started_it(cx: &mut TestAppContext) {
    let activity = Activity::default();
    for width in [420., 900.] {
        let started = activity.begin(&[ID], Operation::Download);
        let (root, panel, cx) = open(card(None, Some("2"), &activity), width, cx);
        work(&panel, DOWNLOAD, Some(downloading()), cx);
        let (button, progress) = (bounds(cx, DOWNLOAD_BUTTON), bounds(cx, DOWNLOAD_PROGRESS));
        if width > 500. {
            assert!(is_beside(progress, button), "{button:?} {progress:?}");
        } else {
            assert!(progress.top() >= button.bottom() && progress.left() == button.left());
        }
        assert!(progress.size.height < px(50.));
        assert!(progress.right() <= bounds(cx, "native-addon-panel").right());
        assert_eq!(cx.debug_bounds(PAGE_PROGRESS), None);
        panel.read_with(cx, |panel, _| {
            let progress = panel.progress.as_ref().unwrap();
            assert_eq!((progress.percent(), progress.speed()), (Some(45), Some(18_000_000)));
        });

        // On another page the button is not there: the end of the page says it.
        panel.update(cx, |panel, _| panel.category = "other".into());
        draw(cx);
        assert_eq!(cx.debug_bounds(DOWNLOAD_PROGRESS), None);
        bounds(cx, PAGE_PROGRESS);

        // A job that has not said anything yet is already visible.
        panel.update(cx, |panel, _| panel.category = "management".into());
        work(&panel, "management.tool.check", None, cx);
        let progress = bounds(cx, "native-progress-management.tool.check");
        assert!(progress.size.height < px(50.));
        assert_eq!(cx.debug_bounds(DOWNLOAD_PROGRESS), None);

        panel.update(cx, |panel, _| panel.request = None);
        draw(cx);
        assert_eq!(cx.debug_bounds("native-progress-management.tool.check"), None);
        assert_eq!(cx.debug_bounds(PAGE_PROGRESS), None);
        drop(started);
        std::fs::remove_dir_all(root).unwrap();
    }
}

/// The secondary actions are in one row, where the texts must not be squeezed.
#[gpui::test]
fn the_progress_of_a_repair_keeps_the_other_buttons_readable(cx: &mut TestAppContext) {
    let activity = Activity::default();
    let _started = activity.begin(&[ID], Operation::Repair);
    let (root, panel, cx) = open(card(Some("2"), Some("2"), &activity), 1100., cx);
    work(&panel, "management.tool.repair", Some(downloading()), cx);
    let progress = bounds(cx, "native-progress-management.tool.repair");
    assert!(is_beside(progress, bounds(cx, REPAIR_BUTTON)));
    assert!(progress.size.height < px(50.), "{progress:?}");
    let remove = bounds(cx, REMOVE_BUTTON);
    assert!(remove.left() > progress.right() || remove.top() > progress.bottom());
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
    let (button, progress) = (bounds(cx, "native-action-get"), bounds(cx, "native-progress-get"));
    assert!(progress.left() > button.right());
    assert!(progress.right() <= bounds(cx, "native-addon-panel").right());

    // An ordinary action, such as a switch, has no ring.
    panel.update(cx, |panel, _| panel.request.as_mut().unwrap().job = false);
    draw(cx);
    assert_eq!(cx.debug_bounds("native-progress-get"), None);
    std::fs::remove_dir_all(root).unwrap();
}
