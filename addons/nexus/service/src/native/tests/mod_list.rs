use super::*;

#[test]
fn installed_mods_are_reordered_by_dropping_and_by_keyboard() {
    let root = fixture_root("reorder");
    let comp = root.join("components/addons/nexus");
    fs::create_dir_all(&comp).unwrap();
    let game_dir = root.join("FakeValheim");
    fs::create_dir_all(game_dir.join("valheim_Data")).unwrap();
    fs::write(game_dir.join("valheim.x86_64"), b"\x7fELFfixture").unwrap();
    fs::write(game_dir.join("valheim_Data/globalgamemanagers"), b"fixture").unwrap();
    let mut svc = Service::new().unwrap();
    let host = json!({ "component_directory": comp });
    let ctx = json!({
        "language": "pt-BR", "directory": game_dir, "native_game": true, "game_name": "Valheim"
    });
    call_view(&mut svc, &host, &ctx);
    for name in ["Alfa", "Beta", "Gama"] {
        let path = root.join(format!("{name}.zip"));
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        zip.start_file(format!("plugins/{name}.dll"), zip::write::FileOptions::default()).unwrap();
        zip.write_all(name.as_bytes()).unwrap();
        zip.finish().unwrap();
        call_action(&mut svc, &host, &ctx, "mods.import", path.to_str());
    }
    let names = |view: &View| installed_rows(view).into_iter().map(|row| row.1).collect::<Vec<_>>();
    let view = call_view(&mut svc, &host, &ctx);
    let start = names(&view);
    assert_eq!(start.len(), 3);
    let id = |view: &View, index: usize| installed_rows(view)[index].2.clone().expect("sortable row").value;

    let (first, last) = (id(&view, 0), id(&view, 2));
    let status = finish_job(&mut svc, &host, &ctx, "mods.reorder", &format!("{first}:{last}:after"));
    assert!(status["error"].is_null(), "{status}");
    let view = call_view(&mut svc, &host, &ctx);
    assert_eq!(names(&view), [&start[1], &start[2], &start[0]].map(String::clone));

    finish_job(&mut svc, &host, &ctx, "mods.reorder", &format!("{first}:up"));
    // A filtered list keeps the positions of the complete one.
    call_action(&mut svc, &host, &ctx, "mods.filter", Some(&start[0]));
    let view = call_view(&mut svc, &host, &ctx);
    assert_eq!(installed_rows(&view).iter().map(|row| row.0.as_str()).collect::<Vec<_>>(), ["2"]);
    call_action(&mut svc, &host, &ctx, "mods.filter", Some(""));

    // Closing the search only clears the search.
    call_action(&mut svc, &host, &ctx, "mods.search.toggle", None);
    call_view(&mut svc, &host, &ctx);
    svc.state.order_tab = order_tab::Tab::Tools;
    call_action(&mut svc, &host, &ctx, "mods.search.toggle", None);
    assert!(!svc.state.mod_search_open && svc.state.order_tab == order_tab::Tab::Tools);

    // A new profile copies the current one; the active profile offers no removal.
    call_action(&mut svc, &host, &ctx, "profiles.create", Some("  Segundo  "));
    let view = call_view(&mut svc, &host, &ctx);
    let profiles = serde_json::to_string(view.categories.iter().find(|c| c.id == "profiles").unwrap()).unwrap();
    assert!(profiles.contains("\"Segundo\"") && !profiles.contains("profiles.delete"), "{profiles}");

    call_action(&mut svc, &host, &ctx, "mods.batch.toggle", None);
    let view = call_view(&mut svc, &host, &ctx);
    assert_eq!(names(&view), [&start[1], &start[0], &start[2]].map(String::clone));
    assert!(installed_rows(&view).iter().all(|row| row.2.is_none()), "selecting blocks ordering");

    paths::reset_for_test();
    let _ = fs::remove_dir_all(root);
}

#[test]
fn subpages_and_local_mod_lifecycle_validate() {
    let root = fixture_root("subpages");
    let comp = root.join("components/addons/nexus");
    fs::create_dir_all(&comp).unwrap();
    let game_dir = root.join("FakeValheim");
    fs::create_dir_all(game_dir.join("valheim_Data")).unwrap();
    fs::write(game_dir.join("valheim.x86_64"), b"\x7fELFfixture").unwrap();
    fs::write(game_dir.join("valheim_Data/globalgamemanagers"), b"fixture").unwrap();

    // Create a minimal .zip archive to import as a local mod
    let zip_path = root.join("TestPlugin.zip");
    {
        let file = fs::File::create(&zip_path).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        let opts = zip::write::FileOptions::default();
        zw.start_file("plugins/TestPlugin.dll", opts).unwrap();
        zw.write_all(b"MZfake-plugin").unwrap();
        zw.finish().unwrap();
    }

    let mut svc = Service::new().unwrap();
    let host = json!({ "component_directory": comp });
    let ctx = json!({
        "language": "pt-BR",
        "directory": game_dir,
        "native_game": true,
        "game_name": "Valheim"
    });

    // Open full-screen Catalog subpage disconnected and verify explanatory gate + browser CTA
    let prev_tmp = crate::account_oauth::is_temporary().unwrap_or(false);
    let _ = api::set_temporary_storage(true);
    call_action(&mut svc, &host, &ctx, "mods.tile.catalog.empty", None);
    let cat_view = call_view(&mut svc, &host, &ctx);
    let sp = cat_view.subpage.as_ref().expect("catalog subpage open");
    assert!(sp.fullscreen);
    assert!(sp.title.is_empty() && sp.subtitle.is_empty());
    assert_eq!(sp.breadcrumbs.last().unwrap().label, "Catálogo Nexus");
    match sp.sections[0].controls.first() {
        Some(ui::Control::Callout {
            title,
            items,
            actions,
            ..
        }) => {
            assert_eq!(title, "Conecte sua conta do Nexus Mods");
            assert!(
                items.is_empty(),
                "disconnected callout should not render inner info items: {items:?}"
            );
            assert!(actions.iter().any(|c| matches!(
                c,
                ui::Control::Button { id, label, enabled: true, .. }
                    if id == "conn.login.primary" && label == "Fazer login no navegador"
            )));
            assert!(actions.iter().any(|c| matches!(
                c,
                ui::Control::Link { url, .. } if url == "https://users.nexusmods.com/register"
            )));
        }
        other => panic!("expected disconnected Callout on catalog subpage, got {other:?}"),
    }
    let collections_tab = cat_view
        .categories
        .iter()
        .find(|c| c.id == "collections")
        .expect("collections category present");
    assert_eq!(collections_tab.label, "Coleções");
    assert_eq!(collections_tab.icon, "menu-cube");
    let collections_json = serde_json::to_string(collections_tab).unwrap();
    assert!(
        collections_json.contains("conn.login.primary"),
        "expected disconnected collections tab to include Callout with conn.login.primary: {collections_json}"
    );
    for forbidden in [
        "mods.tile.catalog",
        "catalog.domain",
        "catalog.open_associate",
        "Catálogo",
        "Login seguro pelo navegador",
        "Mods locais continuam livres",
        "Instalação guiada de coleções",
    ] {
        assert!(
            !collections_json.contains(forbidden),
            "collections tab must not contain catalog control/copy ({forbidden}): {collections_json}"
        );
    }
    call_action(&mut svc, &host, &ctx, "catalog.close", None);
    assert!(call_view(&mut svc, &host, &ctx).subpage.is_none());
    let _ = api::set_temporary_storage(prev_tmp);

    // Open Collection, Logs (with tab switching), and Profiles modal subpages
    call_action(&mut svc, &host, &ctx, "collection.open", None);
    let col_view = call_view(&mut svc, &host, &ctx);
    assert!(!col_view.subpage.as_ref().unwrap().fullscreen);
    call_action(&mut svc, &host, &ctx, "dialog.close", None);

    call_action(&mut svc, &host, &ctx, "logs.open", None);
    call_action(&mut svc, &host, &ctx, "logs.tab", Some("previous"));
    call_action(&mut svc, &host, &ctx, "logs.tab", Some("mods"));
    let log_view = call_view(&mut svc, &host, &ctx);
    assert!(!log_view.subpage.as_ref().unwrap().fullscreen);
    call_action(&mut svc, &host, &ctx, "dialog.close", None);

    call_action(&mut svc, &host, &ctx, "profiles.open", None);
    let prof_view = call_view(&mut svc, &host, &ctx);
    assert!(!prof_view.subpage.as_ref().unwrap().fullscreen);
    call_action(&mut svc, &host, &ctx, "dialog.close", None);

    // Import local mod, inspect it, and exercise batch selection mode
    call_action(
        &mut svc,
        &host,
        &ctx,
        "mods.import",
        Some(zip_path.to_str().unwrap()),
    );
    let gid = svc.state.active_game_id.clone().expect("active game id");
    let g = svc
        .rt
        .block_on(api::get_game(&gid))
        .unwrap()
        .expect("game created");
    let first_mod = g.mods.first().expect("mod imported");
    let msid = safe_id(&first_mod.id);
    call_action(&mut svc, &host, &ctx, &format!("mods.info.{msid}"), None);
    let insp = call_view(&mut svc, &host, &ctx);
    assert!(insp.subpage.is_some());
    call_action(&mut svc, &host, &ctx, "dialog.close", None);

    call_action(&mut svc, &host, &ctx, "mods.batch.toggle", None);
    call_action(&mut svc, &host, &ctx, "mods.batch.all", None);
    call_action(&mut svc, &host, &ctx, "mods.batch.toggle", None);
    let mods_with_items = call_view(&mut svc, &host, &ctx);
    assert!(matches!(
        mods_with_items.categories[0].sections[0].controls.first(),
        Some(ui::Control::Split { right, .. })
            if matches!(
                right.first(),
                Some(ui::Control::TileGrid { stack: true, tiles })
                    if tiles.len() == 2 && tiles[0].id == "mods.tile.catalog"
            )
    ));

    paths::reset_for_test();
    let _ = fs::remove_dir_all(root);
}
