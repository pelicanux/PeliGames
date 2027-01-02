//! The tab of the updates and its queue, without any download.
use super::store::{WIDTHS, act, change, install, install_current, resize, store};
use crate::{
    screens::{appimage::tests::click, hub::{Action, View, queue::Job}},
    state::Shell,
};
use gpui::{Entity, TestAppContext, VisualTestContext, point, px};
use peligames_desktop::addons::Progress;

const IDS: [&str; 3] = ["optiscaler", "anr", "nexus"];

/// With `busy` the Hub is doing something else, and what is asked for has to wait.
fn outdated(shell: &Entity<Shell>, cx: &mut VisualTestContext, busy: bool) {
    change(shell, cx, |shell| {
        for id in IDS {
            install(shell.hub.overview.as_mut().unwrap(), id, &["0.0.1"]);
        }
        shell.hub.busy = busy;
        shell.hub.view = View::Updates;
    });
}

fn jobs(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> [Option<Job>; 3] {
    shell.read_with(cx, |shell, _| IDS.map(|id| shell.hub.queue.job(id)))
}

#[gpui::test]
fn one_button_puts_every_update_in_the_queue(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("updates-all", cx);
    click(cx, "hub-view-updates");
    assert!(cx.debug_bounds("hub-up-to-date").is_some());
    assert!(cx.debug_bounds("hub-update-all").is_none());
    outdated(&shell, cx, true);
    assert_eq!(shell.read_with(cx, |shell, _| shell.hub_update_count()), 3);
    for width in WIDTHS {
        resize(cx, width, 900.);
        let row = cx.debug_bounds("hub-update-row-nexus").unwrap();
        let button = cx.debug_bounds("hub-update-nexus").unwrap();
        assert!(button.left() > row.left() && button.right() < row.right(), "at {width}");
    }
    click(cx, "hub-update-all");
    assert_eq!(jobs(&shell, cx), [Some(Job::Waiting); 3]);

    // The first press on the button that took the place of the other one only shows what it does.
    let button = cx.debug_bounds("hub-update-anr").unwrap().center();
    cx.simulate_mouse_move(button, None, Default::default());
    cx.run_until_parked();
    click(cx, "hub-update-anr");
    assert_eq!(jobs(&shell, cx), [Some(Job::Waiting), None, Some(Job::Waiting)]);
}

#[gpui::test]
fn the_store_can_be_seen_while_the_queue_goes_on(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("updates-running", cx);
    outdated(&shell, cx, true);
    act(&shell, cx, Action::Install(IDS.map(String::from).to_vec()));
    change(&shell, cx, |shell| {
        shell.hub.busy_id = shell.hub.queue.start();
        shell.hub.queue.report(Progress {
            id: IDS[0].into(),
            phase: "downloading",
            downloaded: 42,
            total: 100,
        });
    });
    assert_eq!(jobs(&shell, cx), [Some(Job::Running), Some(Job::Waiting), Some(Job::Waiting)]);
    click(cx, "hub-view-explore");
    assert!(cx.debug_bounds("hub-card-job-optiscaler").is_some());
    click(cx, "hub-card-nexus");
    assert!(cx.debug_bounds("hub-page-job").is_some());
    // Nothing else can be changed meanwhile.
    act(&shell, cx, Action::Enable("nexus".into(), false));
    act(&shell, cx, Action::Configure("nexus".into()));
    shell.read_with(cx, |shell, _| {
        assert!(shell.hub.switching.is_none() && shell.hub.configure.is_none());
    });
    act(&shell, cx, Action::List);
    click(cx, "hub-view-updates");
    click(cx, "hub-cancel-all");
    assert_eq!(jobs(&shell, cx), [Some(Job::Running), None, None], "the running one ends by itself");
    cx.simulate_mouse_move(point(px(1.), px(1.)), None, Default::default());

    change(&shell, cx, |shell| {
        install_current(shell, "optiscaler");
        shell.hub_job_done(None);
        shell.hub.busy = false;
    });
    assert!(cx.debug_bounds("hub-updated-optiscaler").is_some());
    assert_eq!(shell.read_with(cx, |shell, _| shell.hub_update_count()), 2);
    change(&shell, cx, |shell| shell.hub.enter());
    assert!(cx.debug_bounds("hub-update-row-optiscaler").is_none(), "another visit starts again");
}

#[gpui::test]
fn a_failure_stays_with_its_add_on(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("updates-failed", cx);
    outdated(&shell, cx, true);
    act(&shell, cx, Action::Install(vec!["anr".into()]));
    change(&shell, cx, |shell| {
        shell.hub.queue.start();
        shell.hub_job_done(Some(&"no network".into()));
    });
    assert_eq!(jobs(&shell, cx), [None; 3]);
    shell.read_with(cx, |shell, _| {
        assert!(shell.hub.queue.failed("anr") && !shell.hub.queue.failed("nexus"));
        assert!(shell.hub.error.as_ref().unwrap().ends_with(": no network"));
    });
    assert!(cx.debug_bounds("hub-messages").is_some());
}
