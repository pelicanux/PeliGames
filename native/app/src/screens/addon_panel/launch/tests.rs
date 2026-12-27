use super::*;
use gpui::{AppContext, TestAppContext};
use peligames_addon_kit::{
    manifest::{Capability, Category, Contribution, Manifest, Target},
    package,
};
use peligames_desktop::{GameInfo, addons::Operation};
use serde_json::json;
use std::{fs, path::PathBuf, sync::Arc};

/// Answers like a real service and writes every request to a file the test reads.
const SERVICE: &str = r#"#!/bin/sh
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed 's/.*"id":\([0-9][0-9]*\).*/\1/')
  case "$line" in
    *'"method":"initialize"'*) result='{"host_api":1,"addon_id":"frames","addon_version":"0.1.0"}';;
    *'"method":"native.action"'*) printf '%s\n' "$line" >> 'LOG'; result='{"launch":{"selection":{"enabled":true,"data":{"multiplier":2}}}}';;
    *'"method":"native.view"'*) printf '%s\n' "$line" >> 'LOG'; result='{"title":"Frames","categories":[],"notice":null}';;
    *) result=null;;
  esac
  printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$id" "$result"
done
"#;

struct Fixture {
    root: PathBuf,
    host: DesktopServices,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
impl Fixture {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir()
            .join(format!("peligames-panel-launch-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("game")).unwrap();
        let host = DesktopServices::open(root.join("config")).unwrap();
        Self { root, host }
    }
    fn log(&self) -> PathBuf {
        self.root.join("requests")
    }
    fn contexts(&self) -> Vec<ui::Context> {
        fs::read_to_string(self.log())
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .map(|value| {
                let context = value.pointer("/params/request/context").unwrap();
                serde_json::from_value(context.clone()).unwrap()
            })
            .collect()
    }
    /// The declarations of a frame generator that never touches the game's folder.
    fn install(&self) {
        let mut manifest: Manifest = serde_json::from_str(include_str!(
            "../../../../../../addons/_infra/template/manifest.json"
        ))
        .unwrap();
        manifest.id = "frames".into();
        manifest.category = Some(Category::FrameGeneration);
        manifest.capabilities = vec![Capability::NativeLaunch];
        manifest.contributions = vec![Contribution {
            target: Target::GameFrameGeneration,
            route: "game".into(),
            ..manifest.contributions[0].clone()
        }];
        let payload = self.root.join("payload");
        fs::create_dir_all(payload.join("bin")).unwrap();
        fs::create_dir_all(payload.join("ui")).unwrap();
        fs::write(payload.join("LICENSE"), "GPL-3.0-only fixture").unwrap();
        fs::write(payload.join("ui/index.native.json"), r#"{"schema_version":1}"#).unwrap();
        let service = SERVICE.replace("LOG", self.log().to_str().unwrap());
        fs::write(payload.join("bin/example-service"), service).unwrap();
        let bytes = package::pack(manifest, &payload).unwrap();
        let file = self.root.join("frames.pg");
        fs::write(&file, &bytes).unwrap();
        for operation in [
            Operation::Import(file, package::digest(&bytes)),
            Operation::Enable("frames".into(), true),
        ] {
            self.host.addon_operation(operation, Arc::new(|_| {})).unwrap();
        }
    }
    fn binding(&self) -> Binding {
        let mut game = LibraryGame::from_info(GameInfo {
            name: "Fixture".into(),
            path: self.root.join("game").to_string_lossy().into_owned(),
            launcher: "Faugus".into(),
            app_id: Some("fixture".into()),
            cover_url: None,
        });
        game.external_id = Some("Faugus:native:fixture".into());
        let sources = Sources {
            home: self.root.join("home"),
            peligames_config: self.root.join("config"),
        };
        (sources, game)
    }
}

#[test]
fn only_marked_packages_receive_launch_facts() {
    let f = Fixture::new("facts");
    let binding = f.binding();
    let mut context = ui::Context::default();
    describe(&f.host, "frames", Some(&binding), &mut context).unwrap();
    assert!(context.launch.is_none());
    context.launch = Some(Default::default());
    describe(&f.host, "frames", None, &mut context).unwrap();
    assert!(!context.launch.as_ref().unwrap().supported);
    describe(&f.host, "frames", Some(&binding), &mut context).unwrap();
    assert!(context.launch.unwrap().supported);
}

#[test]
fn a_selection_needs_no_folder_and_a_line_still_does() {
    let f = Fixture::new("apply");
    let binding = f.binding();
    let send = |launch: Value| apply(&f.host, "frames", &binding, None, &launch).unwrap_err();
    for line in [json!({}), json!({"line": null}), json!({"line": "A=1"})] {
        assert_eq!(send(line), "Game directory unavailable");
    }
    let choice = json!({"selection": {"enabled": true, "data": {}}});
    assert!(send(choice.clone()).contains("Ative este add-on"));
    f.install();
    apply(&f.host, "frames", &binding, None, &choice).unwrap();
    let incomplete = send(json!({"selection": {"data": {}}}));
    assert!(incomplete.contains("configuração de inicialização inválida"), "{incomplete}");
}

#[gpui::test]
fn a_package_without_game_files_opens_saves_its_choice_and_hears_about_the_game(
    cx: &mut TestAppContext,
) {
    cx.executor().allow_parking();
    let f = Fixture::new("panel");
    f.install();
    let context = ui::Context {
        launch: Some(Default::default()),
        ..Default::default()
    };
    let panel = cx.new(|cx| {
        Panel::new_game_with_category(
            f.host.clone(),
            "frames".into(),
            Target::GameFrameGeneration,
            "game".into(),
            context,
            f.binding(),
            false,
            None,
            cx,
        )
    });
    cx.run_until_parked();
    panel.read_with(cx, |panel, _| {
        assert_eq!(panel.error, None);
        assert!(panel.view.is_some());
    });
    let first = f.contexts().pop().unwrap();
    assert_eq!(first.directory, None);
    assert!(!first.running);
    let launch = first.launch.unwrap();
    assert!(launch.supported && launch.selection.is_none());

    panel.update(cx, |panel, cx| panel.trigger_action("enable".into(), cx));
    cx.run_until_parked();
    let own = f.contexts().pop().unwrap().launch.unwrap().selection.unwrap();
    assert!(own.enabled);
    assert_eq!(own.data["multiplier"], 2);

    // The same page learns that the game opened, once.
    let asked = f.contexts().len();
    for _ in 0..2 {
        panel.update(cx, |panel, cx| panel.set_running(true, cx));
        cx.run_until_parked();
    }
    assert_eq!(f.contexts().len(), asked + 1);
    assert!(f.contexts().pop().unwrap().running);

    // Changed during a request: the answer in flight is old, so it asks again.
    panel.update(cx, |panel, cx| {
        panel.refresh_silent(cx);
        panel.set_running(false, cx);
        assert!(panel.stale);
    });
    cx.run_until_parked();
    assert!(!f.contexts().pop().unwrap().running);
    panel.read_with(cx, |panel, _| assert!(!panel.stale && panel.request.is_none()));
}
