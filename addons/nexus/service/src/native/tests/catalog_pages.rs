use super::*;

#[test]
fn catalog_subpage_survives_hub_settings_view_and_idle_watcher_stops_polling() {
    let root = fixture_root("catalog-persistence");
    let comp = root.join("components/addons/nexus");
    fs::create_dir_all(&comp).unwrap();
    let game_dir = root.join("FakeValheim");
    fs::create_dir_all(game_dir.join("valheim_Data")).unwrap();
    fs::write(game_dir.join("valheim.x86_64"), b"\x7fELFfixture").unwrap();
    fs::write(game_dir.join("valheim_Data/globalgamemanagers"), b"fixture").unwrap();

    let prev_tmp = crate::account_oauth::is_temporary().unwrap_or(false);
    let _ = api::set_temporary_storage(true);

    let mut svc = Service::new().unwrap();
    let host = json!({ "component_directory": comp });
    let hub_ctx = json!({ "language": "pt-BR", "directory": null, "native_game": false });
    let game_ctx = json!({
        "language": "pt-BR",
        "directory": game_dir,
        "native_game": true,
        "game_name": "Valheim"
    });

    // Open full-screen Catalog subpage on the game.
    let _ = call_view(&mut svc, &host, &game_ctx);
    call_action(&mut svc, &host, &game_ctx, "mods.tile.catalog.empty", None);
    let cat_view = call_view(&mut svc, &host, &game_ctx);
    assert!(
        cat_view.subpage.as_ref().is_some_and(|s| s.fullscreen && s.back_id == "catalog.close"),
        "expected fullscreen catalog open"
    );

    // A Hub Settings view must not close the active game's catalog subpage.
    let hub_view = call_view(&mut svc, &host, &hub_ctx);
    assert!(hub_view.subpage.is_none());

    let after_hub_view = call_view(&mut svc, &host, &game_ctx);
    assert!(
        after_hub_view.subpage.as_ref().is_some_and(|s| s.fullscreen && s.back_id == "catalog.close"),
        "catalog subpage must remain open after a Hub settings view"
    );

    // Idle watcher flag clears and stops 900ms polling when no watcher or download is active.
    let settled_view = call_view(&mut svc, &host, &game_ctx);
    assert!(settled_view.refresh_ms.is_none());

    let _ = api::set_temporary_storage(prev_tmp);
    paths::reset_for_test();
    let _ = fs::remove_dir_all(root);
}

#[test]
fn mod_detail_subpage_renders_without_translation_control_or_handler() {
    let root = fixture_root("detail-no-translate");
    let comp = root.join("components/addons/nexus");
    fs::create_dir_all(&comp).unwrap();
    let game_dir = root.join("FakeValheim");
    fs::create_dir_all(game_dir.join("valheim_Data")).unwrap();
    fs::write(game_dir.join("valheim.x86_64"), b"\x7fELFfixture").unwrap();
    fs::write(game_dir.join("valheim_Data/globalgamemanagers"), b"fixture").unwrap();

    let mut svc = Service::new().unwrap();
    let host = json!({ "component_directory": comp });
    let game_ctx = json!({
        "language": "pt-BR",
        "directory": game_dir,
        "native_game": true,
        "game_name": "Valheim"
    });
    let _ = call_view(&mut svc, &host, &game_ctx);

    let draft = state::DetailDraft {
        mod_id: 42,
        details: json!({
            "info": {
                "mod_id": 42,
                "name": "Better UI",
                "author": "Author",
                "version": "1.2.3",
                "description": "Improves the HUD layout.",
                "summary": "HUD tweak"
            },
            "requirements": { "items": [], "dlc": [] },
            "files": []
        }),
        show_requirements: false,
    };
    svc.state.subpage = Some(Subpage::ModDetail(draft));

    let view = call_view(&mut svc, &host, &game_ctx);
    let serialized = serde_json::to_string(&view).unwrap();
    assert!(serialized.contains("Improves the HUD layout."));
    assert!(!serialized.contains("catalog.detail.translate"));
    assert!(!serialized.contains("MyMemory"));
    assert!(!serialized.contains("Traduzir descrição"));

    let game_id = svc.state.active_game_id.clone().unwrap();
    let handled = catalog::detail::handle_action(&mut svc, &game_id, "catalog.detail.translate", "")
        .unwrap();
    assert!(handled.is_none());

    paths::reset_for_test();
    let _ = fs::remove_dir_all(root);
}
