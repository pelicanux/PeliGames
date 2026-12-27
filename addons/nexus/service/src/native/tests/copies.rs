use super::*;

#[test]
fn backups_are_listed_by_game_name() {
    let mut state = UiState::default();
    state.hub_subtab = "backup".into();
    let account = api::AccountState {
        account: None,
        pending: false,
        temporary: false,
        in_use: false,
        keyring_error: None,
    };
    let list = json!([{ "game_id": "0a1b", "name": "Valheim", "enabled": true, "updating": false }]);
    let hub = hub::category(&UiText::from_lang("pt-BR"), &state, &account, &Value::Null, &list);
    let labels: Vec<_> = hub
        .sections
        .iter()
        .flat_map(|section| &section.controls)
        .filter_map(|control| match control {
            ui::Control::Row { label, .. } => Some(label.as_str()),
            _ => None,
        })
        .collect();
    assert!(labels.contains(&"Valheim") && !labels.contains(&"0a1b"), "{labels:?}");
}

#[test]
fn native_view_recovers_backup_immediately_on_first_open_and_empty_placeholder() {
    let root = fixture_root("backup-recovery");
    let comp_1 = root.join("comp1/components/addons/nexus");
    let game_dir = root.join("Valheim");
    let zip_path = root.join("BepMod.zip");
    fs::create_dir_all(game_dir.join("valheim_Data")).unwrap();
    fs::create_dir_all(game_dir.join("BepInEx/plugins")).unwrap();
    fs::write(game_dir.join("valheim.x86_64"), b"\x7fELFfixture").unwrap();
    fs::write(game_dir.join("valheim_Data/globalgamemanagers"), b"fixture").unwrap();
    fs::create_dir_all(&comp_1).unwrap();
    {
        let file = fs::File::create(&zip_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::FileOptions::default();
        zip.start_file("plugins/TestMod.dll", opts).unwrap();
        zip.write_all(b"mod-bytes").unwrap();
        zip.finish().unwrap();
    }

    let ctx = json!({
        "language": "pt-BR",
        "directory": game_dir.to_string_lossy(),
        "native_game": true,
        "game_id": "Steam:native::892970",
        "game_name": "Valheim",
        "launcher": "Steam",
        "app_id": "Steam:native::892970",
        "prefix": null,
        "proton": null,
        "executable": null
    });
    let host_1 = json!({ "component_directory": comp_1.to_string_lossy() });
    let mut svc_1 = Service::new().unwrap();
    call_action(
        &mut svc_1,
        &host_1,
        &ctx,
        "mods.import",
        Some(zip_path.to_str().unwrap()),
    );
    let gid = svc_1.state.active_game_id.clone().expect("active game id");
    crate::commands::mod_backup::write_snapshot_for_game(
        &gid,
        &game_dir.join(".peligames/mod-recovery"),
    )
    .unwrap();
    drop(svc_1);

    // Simulate a clean host profile where only `.peligames/mod-recovery` exists on disk.
    fs::remove_dir_all(game_dir.join(".peligames/mods")).unwrap();
    let comp_2 = root.join("comp2/components/addons/nexus");
    fs::create_dir_all(&comp_2).unwrap();
    let host_2 = json!({ "component_directory": comp_2.to_string_lossy() });
    let mut svc_2 = Service::new().unwrap();
    let view = call_view(&mut svc_2, &host_2, &ctx);
    let rendered = serde_json::to_string(&view).unwrap();
    assert!(
        rendered.contains("BepMod"),
        "recovered backup mod must appear on first open: {rendered}"
    );
    drop(svc_2);

    // Also verify recovery replaces an empty unprofiled placeholder entry in library.json
    // and never mixes launcher advanced/gamescope config into Nexus storage.
    fs::remove_dir_all(game_dir.join(".peligames/mods")).unwrap();
    let comp_3 = root.join("comp3/components/addons/nexus");
    fs::create_dir_all(&comp_3).unwrap();
    let placeholder_id = uuid::Uuid::new_v4().to_string();
    fs::write(
        comp_3.join("library.json"),
        serde_json::to_vec_pretty(&json!({
            "games": [{
                "id": placeholder_id,
                "advanced": { "schema_version": 0, "gamescope": null },
                "game": {
                    "id": "Steam:native::892970",
                    "name": "Valheim",
                    "directory": game_dir.to_string_lossy()
                },
                "platform": "native",
                "mods": [],
                "nexus_domain": "valheim"
            }]
        }))
        .unwrap(),
    )
    .unwrap();
    let host_3 = json!({ "component_directory": comp_3.to_string_lossy() });
    let mut svc_3 = Service::new().unwrap();
    let view_3 = call_view(&mut svc_3, &host_3, &ctx);
    let rendered_3 = serde_json::to_string(&view_3).unwrap();
    let saved_lib_3 = fs::read_to_string(comp_3.join("library.json")).unwrap();
    assert!(
        rendered_3.contains("BepMod"),
        "expected recovered mod after replacing placeholder; comp_3 library={saved_lib_3}, view_3={rendered_3}",
    );
    assert!(!saved_lib_3.contains("gamescope") && !saved_lib_3.contains("\"advanced\""));

    // Live search filter stays hidden until toggled open, uses cached game view, and resets on close.
    assert!(
        !rendered_3.contains("\"mods.filter\""),
        "search input should be collapsed behind mods.search.toggle by default"
    );
    assert!(rendered_3.contains("\"mods.search.toggle\""));
    call_action(&mut svc_3, &host_3, &ctx, "mods.search.toggle", None);
    call_action(&mut svc_3, &host_3, &ctx, "mods.filter", Some("zzzz"));
    let empty_view = call_view(&mut svc_3, &host_3, &ctx);
    let empty_json = serde_json::to_string(&empty_view).unwrap();
    assert!(!empty_json.contains("\"BepMod\""), "filtered out mod should disappear: {empty_json}");
    call_action(&mut svc_3, &host_3, &ctx, "mods.filter", Some("Bep"));
    let hit_view = call_view(&mut svc_3, &host_3, &ctx);
    assert!(serde_json::to_string(&hit_view).unwrap().contains("BepMod"));
    call_action(&mut svc_3, &host_3, &ctx, "mods.search.toggle", None);
    let closed_view = call_view(&mut svc_3, &host_3, &ctx);
    let closed_json = serde_json::to_string(&closed_view).unwrap();
    assert!(!closed_json.contains("\"mods.filter\""), "toggling search off should collapse input");
    assert!(closed_json.contains("BepMod"), "closing search should clear active filter");

    paths::reset_for_test();
    let _ = fs::remove_dir_all(root);
}
