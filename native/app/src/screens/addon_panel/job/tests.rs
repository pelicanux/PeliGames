use super::{Stop, Way};
use crate::screens::addon_panel::Panel;
use gpui::{AppContext, TestAppContext};
use peligames_addon_kit::{
    fixture,
    manifest::{Contribution, Target},
    native_ui::Context,
    package,
};
use peligames_desktop::{DesktopServices, addons::Operation};
use std::{fs, path::Path, sync::Arc, time::Duration};

/// A download that ends when the file END exists. LOG has the methods that were called.
const SERVICE: &str = r#"#!/bin/sh
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed 's/.*"id":\([0-9][0-9]*\),"method.*/\1/')
  method=$(printf '%s' "$line" | sed 's/.*"method":"\([a-z.]*\)".*/\1/')
  printf '%s\n' "$method" >> 'LOG'
  case "$method" in
    initialize) result='{"host_api":1,"addon_id":"tool","addon_version":"0.1.0"}';;
    native.action)
      case "$line" in
        *tool.cancel*) result=null; : > 'END';;
        *) result='ANSWER'; working=yes;;
      esac;;
    job.inspect)
      done=false; [ -e 'END' ] && { done=true; working=; }
      result='{"id":1,"done":'$done',"progress":{"phase":"downloading","downloaded":30,"total":120},"result":null,"error":null,"cancel":"tool.cancel"}';;
    native.view) result='{"title":"'${working:-ready}'","categories":[],"notice":null}';;
    *) result=null;;
  esac
  printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$id" "$result"
done
"#;

fn install(root: &Path, answer: &str) -> DesktopServices {
    let mut manifest = fixture::manifest("tool");
    manifest.entrypoints.ui = Some("ui/index.native.json".into());
    manifest.contributions = vec![Contribution {
        target: Target::Settings,
        route: "preferences".into(),
        title: "Tool".into(),
        descriptions: Default::default(),
        reset_category: None,
    }];
    let service = SERVICE
        .replace("LOG", root.join("log").to_str().unwrap())
        .replace("END", root.join("end").to_str().unwrap())
        .replace("ANSWER", answer);
    let bytes = fixture::pack(manifest, &service);
    let file = root.join("tool.pg");
    fs::write(&file, &bytes).unwrap();
    let host = DesktopServices::open(root.join("config")).unwrap();
    for operation in [
        Operation::Import(file, package::digest(&bytes)),
        Operation::Enable("tool".into(), true),
    ] {
        host.addon_operation(operation, Arc::new(|_| {})).unwrap();
    }
    host
}

/// Runs a download and returns the title of the page while it runs.
fn download(name: &str, answer: &str, stop: bool, cx: &mut TestAppContext) -> String {
    cx.executor().allow_parking();
    let root = std::env::temp_dir().join(format!("peligames-panel-job-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let host = install(&root, answer);
    let panel = cx.new(|cx| {
        let route = "preferences".into();
        Panel::new(host, "tool".into(), Target::Settings, route, Context::default(), cx)
    });
    cx.run_until_parked();
    panel.update(cx, |panel, cx| panel.trigger_action("get".into(), cx));
    cx.run_until_parked();
    let during = panel.read_with(cx, |panel, _| {
        assert!(panel.busy());
        assert_eq!(panel.progress.as_ref().unwrap().percent(), Some(25));
        panel.view.as_ref().unwrap().title.clone()
    });
    if stop {
        panel.update(cx, |panel, cx| {
            assert_eq!(panel.stop, Stop::Possible(Way::Action("tool.cancel".into())));
            panel.stop_job(cx);
            assert!(panel.stop.asked());
        });
    } else {
        fs::write(root.join("end"), "").unwrap();
    }
    cx.executor().advance_clock(Duration::from_millis(250));
    cx.run_until_parked();
    panel.read_with(cx, |panel, _| {
        assert!(!panel.busy() && panel.error.is_none());
        assert_eq!(panel.stop, Stop::Unavailable);
        assert_eq!(panel.view.as_ref().unwrap().title, "ready");
    });
    let log = fs::read_to_string(root.join("log")).unwrap();
    assert_eq!(log.lines().last(), Some("native.view"));
    fs::remove_dir_all(&root).unwrap();
    during
}

#[gpui::test]
fn a_service_can_show_that_its_job_started(cx: &mut TestAppContext) {
    assert_eq!(download("refresh", r#"{"job":1,"refresh":true}"#, false, cx), "yes");
}

/// What packages made before `refresh` existed answer.
#[gpui::test]
fn the_page_waits_for_the_end_of_other_jobs(cx: &mut TestAppContext) {
    assert_eq!(download("plain", r#"{"job":1}"#, false, cx), "ready");
}

#[gpui::test]
fn stopping_a_job_calls_the_action_that_it_told(cx: &mut TestAppContext) {
    // The script only ends this job when it receives that action.
    download("stop", r#"{"job":1}"#, true, cx);
}

#[test]
fn a_job_that_goes_on_after_the_request_can_be_stopped_again() {
    let way = || Some(Way::SystemComponent);
    let mut stop = Stop::default();
    stop.offer(way(), true);
    assert_eq!(stop, Stop::Possible(Way::SystemComponent));
    stop = Stop::Sent;
    stop.offer(way(), false);
    assert!(stop.asked());
    stop.offer(None, true);
    assert_eq!(stop, Stop::Unavailable);
}
