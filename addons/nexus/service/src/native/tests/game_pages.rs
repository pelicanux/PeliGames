use super::*;

#[test]
fn hub_and_game_views_place_connection_inside_gerenciar_and_validate() {
    let root = fixture_root("views");
    let comp = root.join("components/addons/nexus");
    fs::create_dir_all(&comp).unwrap();
    let game_dir = root.join("FakeValheim");
    fs::create_dir_all(game_dir.join("valheim_Data")).unwrap();
    fs::write(game_dir.join("valheim.x86_64"), b"\x7fELFfixture").unwrap();
    fs::write(game_dir.join("valheim_Data/globalgamemanagers"), b"fixture").unwrap();

    let mut svc = Service::new().unwrap();
    let host = json!({ "component_directory": comp });
    let hub_ctx = json!({ "language": "pt-BR", "directory": null, "native_game": false });
    let game_ctx = json!({
        "language": "pt-BR",
        "directory": game_dir,
        "native_game": true,
        "game_name": "Valheim"
    });

    // 1. Hub (Settings) -> single Gerenciar category with Conexao subtab default
    let hub = call_view(&mut svc, &host, &hub_ctx);
    assert!(hub.subpage.is_none());
    assert_eq!(hub.categories.len(), 1);
    assert_eq!(hub.categories[0].id, "management");
    assert_eq!(hub.categories[0].label, "Gerenciar");
    assert!(hub.categories[0]
        .sections
        .iter()
        .any(|s| s.title.contains("Conexão")));

    // 2. Game details -> full single-responsibility categories, Conexao inside Gerenciar
    let game = call_view(&mut svc, &host, &game_ctx);
    let ids: Vec<&str> = game.categories.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "mods",
            "collections",
            "downloads",
            "order",
            "profiles",
            "backup",
            "diagnostics",
            "management",
            "usage"
        ]
    );
    let mods_cat = &game.categories[0];
    assert!(matches!(
        mods_cat.sections[0].controls.first(),
        Some(ui::Control::EmptyState { title, subtitle, actions })
            if title == "Nenhum mod instalado"
                && subtitle == "Procure no catálogo do Nexus ou instale um arquivo baixado."
                && actions.len() == 2
                && actions[0].id == "mods.tile.catalog.empty"
                && actions[1].id == "mods.import"
    ));
    let mgmt = game.categories.iter().find(|c| c.id == "management").unwrap();
    assert!(mgmt.sections.iter().any(|s| s.title.contains("Conexão")));
    let backup = game.categories.iter().find(|c| c.id == "backup").unwrap();
    assert_eq!(backup.label, "Backup");

    // 3. PillTabs switching inside Hub & Game Gerenciar
    for val in ["backup", "system"] {
        call_action(&mut svc, &host, &hub_ctx, "hub.subtab", Some(val));
        let v = call_view(&mut svc, &host, &hub_ctx);
        assert_eq!(v.categories[0].id, "management");
    }
    call_action(&mut svc, &host, &game_ctx, "mgmt.subtab", Some("game"));
    let gv = call_view(&mut svc, &host, &game_ctx);
    assert!(gv
        .categories
        .iter()
        .find(|c| c.id == "management")
        .unwrap()
        .sections
        .iter()
        .any(|s| s.title.contains("Identificação")));

    let _ = paths::app_root();
    paths::reset_for_test();
    let _ = fs::remove_dir_all(root);
}

#[test]
fn only_another_game_discards_the_choices_of_the_page() {
    let mut svc = Service::new().unwrap();
    svc.sync_active_game("first");
    svc.state.order_tab = order_tab::Tab::Tools;
    svc.state.plugins.query = "sky".into();
    svc.state.collection.optional.insert(7);
    svc.state.mod_filter = "ui".into();
    svc.sync_active_game("first");
    assert!(svc.state.order_tab == order_tab::Tab::Tools);
    assert_eq!(svc.state.plugins.query, "sky");

    svc.state.collection.reference = "collections/first".into();
    svc.sync_active_game("second");
    assert!(svc.state.order_tab == order_tab::Tab::Plugins);
    assert!(svc.state.plugins.query.is_empty() && svc.state.mod_filter.is_empty());
    assert!(svc.state.collection.optional.is_empty() && svc.state.collection.reference.is_empty());
}

#[test]
fn unsupported_game_shows_notice_disables_mod_tabs_and_skips_library_write() {
    crate::commands::nexus_downloads::clear_for_test();
    paths::reset_for_test();
    let root = fixture_root("unsupported");
    let comp = root.join("components/addons/nexus");
    fs::create_dir_all(&comp).unwrap();
    let game_dir = root.join("UnsupportedGame");
    fs::create_dir_all(&game_dir).unwrap();
    fs::write(game_dir.join("unknown_game.x86_64"), b"\x7fELFfixture").unwrap();

    let mut svc = Service::new().unwrap();
    let host = json!({ "component_directory": comp });
    let ctx = json!({
        "language": "pt-BR",
        "directory": game_dir,
        "native_game": true,
        "game_name": "Unsupported Sandbox"
    });

    let view = call_view(&mut svc, &host, &ctx);
    let ids: Vec<&str> = view.categories.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "mods",
            "collections",
            "downloads",
            "order",
            "profiles",
            "backup",
            "diagnostics",
            "management",
            "usage"
        ]
    );
    assert!(view.categories[0].enabled);
    for idx in 1..=6 {
        assert!(
            !view.categories[idx].enabled,
            "expected category {} to be disabled",
            view.categories[idx].id
        );
    }
    assert!(view.categories[7].enabled);
    assert!(view.categories[8].enabled);

    let callout_text = serde_json::to_string(&view.categories[0]).unwrap();
    assert!(callout_text.contains("compatível"));
    assert!(callout_text.contains("não está habilitada"));
    assert!(!comp.join("library.json").exists() || {
        let saved = fs::read_to_string(comp.join("library.json")).unwrap();
        !saved.contains("Unsupported Sandbox") && !saved.contains("UnsupportedGame")
    });

    crate::commands::nexus_downloads::clear_for_test();
    paths::reset_for_test();
    let _ = fs::remove_dir_all(root);
}

#[test]
fn one_shot_select_category_downloads_closes_catalog_subpage() {
    crate::commands::nexus_downloads::clear_for_test();
    paths::reset_for_test();
    let root = fixture_root("redirect");
    let comp = root.join("components/addons/nexus");
    fs::create_dir_all(&comp).unwrap();
    let game_dir = root.join("FakeValheim");
    fs::create_dir_all(game_dir.join("valheim_Data")).unwrap();
    fs::write(game_dir.join("valheim.x86_64"), b"\x7fELFfixture").unwrap();
    fs::write(game_dir.join("valheim_Data/globalgamemanagers"), b"fixture").unwrap();

    let mut svc = Service::new().unwrap();
    let host = json!({ "component_directory": comp });
    let ctx = json!({
        "language": "pt-BR",
        "directory": game_dir,
        "native_game": true,
        "game_name": "Valheim"
    });

    let _ = call_view(&mut svc, &host, &ctx);
    let gid = svc.state.active_game_id.clone().unwrap();

    // 1. tauri_shim redirect from external NXM closes Catalog subpage and emits select_category once
    svc.state.subpage = Some(Subpage::Catalog);
    tauri_shim::request_category_redirect(Some(&gid), "downloads");
    let v1 = call_view(&mut svc, &host, &ctx);
    assert_eq!(v1.select_category.as_deref(), Some("downloads"));
    assert!(v1.subpage.is_none());

    let v2 = call_view(&mut svc, &host, &ctx);
    assert!(v2.select_category.is_none());

    // 2. pending_select_category closes Collection subpage and emits select_category once
    svc.state.subpage = Some(Subpage::Collection);
    svc.state.pending_select_category = Some("downloads".into());
    let v3 = call_view(&mut svc, &host, &ctx);
    assert_eq!(v3.select_category.as_deref(), Some("downloads"));
    assert!(v3.subpage.is_none());

    let v4 = call_view(&mut svc, &host, &ctx);
    assert!(v4.select_category.is_none());

    crate::commands::nexus_downloads::clear_for_test();
    paths::reset_for_test();
    let _ = fs::remove_dir_all(root);
}
