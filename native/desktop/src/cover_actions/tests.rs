use crate::{
    DesktopServices,
    addons::Operation,
    library::{LibraryGame, Sources},
};
use peligames_addon_kit::{
    fixture,
    manifest::{Capability, Contribution, Target},
    package,
};
use peligames_core::library::GameInfo;
use std::{fs, path::Path, sync::Arc};

/// Has a button for `one`, whose action ends in a job with ERROR. LOG has what was asked.
const SERVICE: &str = r#"#!/bin/sh
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed 's/.*"id":\([0-9][0-9]*\),"method.*/\1/')
  method=$(printf '%s' "$line" | sed 's/.*"method":"\([a-z.]*\)".*/\1/')
  printf '%s\n' "$line" >> 'LOG'
  case "$method" in
    initialize) result='{"host_api":1,"addon_id":"NAME","addon_version":"0.1.0"}';;
    native.covers) result='{"actions":[{"game":"/games/one","action":"mods.play","label":"With mods"},{"game":"/games/two","action":"mods.play","label":""}]}';;
    native.action) result='{"job":7}';;
    job.inspect) result='{"id":7,"done":true,"progress":null,"result":null,"error":ERROR}';;
    *) result=null;;
  esac
  printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$id" "$result"
done
"#;

fn install(host: &DesktopServices, root: &Path, id: &str, background: bool, error: &str) {
    let mut manifest = fixture::manifest(id);
    manifest.entrypoints.ui = Some("ui/index.native.json".into());
    manifest.capabilities.push(Capability::GameFiles);
    if background {
        manifest.capabilities.push(Capability::BackgroundService);
    }
    manifest.contributions = vec![Contribution {
        target: Target::GameMods,
        route: "game".into(),
        title: "Mods".into(),
        descriptions: Default::default(),
        reset_category: None,
    }];
    let log = root.join(format!("{id}.log"));
    let service = SERVICE
        .replace("LOG", log.to_str().unwrap())
        .replace("NAME", id)
        .replace("ERROR", error);
    let bytes = fixture::pack(manifest, &service);
    let file = root.join(format!("{id}.pg"));
    fs::write(&file, &bytes).unwrap();
    for operation in [
        Operation::Import(file, package::digest(&bytes)),
        Operation::Enable(id.into(), true),
    ] {
        host.addon_operation(operation, Arc::new(|_| {})).unwrap();
    }
}

fn game(path: &str, directory: &Path) -> LibraryGame {
    let mut game = LibraryGame::from_info(GameInfo {
        name: "Game".into(),
        path: path.into(),
        launcher: "PeliGames".into(),
        app_id: None,
        cover_url: None,
    });
    game.directory = Some(directory.to_string_lossy().into_owned());
    game
}

#[test]
fn the_button_of_a_cover_runs_in_its_addon_and_tells_what_failed() {
    for (error, expected) in
        [("null", Ok(())), (r#""no runner""#, Err("no runner".to_string()))]
    {
        let base = tempfile::tempdir().unwrap();
        let config = base.path().join("config");
        let host = DesktopServices::open(config.clone()).unwrap();
        let games = [game("/games/one", base.path()), game("/games/two", base.path())];
        assert!(host.cover_actions("en", &games).is_empty(), "no add-on yet");

        install(&host, base.path(), "mods", true, error);
        install(&host, base.path(), "other", false, error);
        let offers = host.cover_actions("en", &games);
        assert_eq!(offers.len(), 1, "a button without a label is not shown");
        assert_eq!(offers["/games/one"].action.label, "With mods");
        assert!(!base.path().join("other.log").exists(), "it does not work in the background");

        let sources = Sources { home: base.path().join("home"), peligames_config: config };
        let result = host.run_cover_action(&offers["/games/one"], "en", &sources, &games[0]);
        assert_eq!(result, expected);
        let asked = fs::read_to_string(base.path().join("mods.log")).unwrap();
        let action = asked.lines().find(|line| line.contains("native.action")).unwrap();
        let folder = format!(r#""directory":"{}""#, base.path().display());
        assert!(action.contains("mods.play") && action.contains(&folder), "{action}");
    }
}
