use super::*;
use crate::compat::paths;
use peligames_addon_kit::native_ui::View;
use serde_json::json;
use std::{fs, io::Write};

fn fixture_root(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "peligames-nexus-native-{tag}-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn call_view(svc: &mut Service, host: &Value, ctx: &Value) -> View {
    let raw = svc
        .handle(
            "native.view",
            json!({
                "host": host,
                "request": { "context": ctx, "action": null }
            }),
        )
        .unwrap();
    let v: View = serde_json::from_value(raw).unwrap();
    ui::validate(&v).unwrap();
    v
}

fn call_action(svc: &mut Service, host: &Value, ctx: &Value, id: &str, val: Option<&str>) {
    svc.handle(
        "native.action",
        json!({
            "host": host,
            "request": {
                "context": ctx,
                "action": { "id": id, "value": val }
            }
        }),
    )
    .unwrap();
}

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

/// Runs an action whose work continues in the background and returns its outcome.
fn finish_job(svc: &mut Service, host: &Value, ctx: &Value, id: &str, val: &str) -> Value {
    let started = svc
        .handle(
            "native.action",
            json!({ "host": host, "request": { "context": ctx, "action": { "id": id, "value": val } } }),
        )
        .unwrap();
    let job = started["job"].as_u64().expect("background job");
    loop {
        let status = svc.handle("job.inspect", json!({ "id": job })).unwrap();
        if status["done"] == true {
            return status;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn installed_rows(view: &View) -> Vec<(String, String, Option<ui::ReorderItem>)> {
    let Some(ui::Control::Split { left, .. }) = view.categories[0].sections[0].controls.first() else {
        panic!("mods dashboard expected");
    };
    left.iter()
        .find_map(|control| match control {
            ui::Control::ScrollList { items, .. } => Some(items),
            _ => None,
        })
        .unwrap()
        .iter()
        .filter_map(|item| match item {
            ui::Control::Item { badge, title, reorder, .. } => {
                Some((badge.clone().unwrap(), title.clone(), reorder.clone()))
            }
            _ => None,
        })
        .collect()
}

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
    let hub = management::hub_category(&UiText::from_lang("pt-BR"), &state, &account, &Value::Null, &list);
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
fn an_open_log_follows_the_file_and_keeps_its_end() {
    let root = fixture_root("logs");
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
    assert_eq!(call_view(&mut svc, &host, &ctx).refresh_ms, None);
    let game_id = svc.state.active_game_id.clone().unwrap();
    let folder = svc.rt.block_on(api::logs_folder(&game_id)).unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    fs::write(folder.join("session-started-ms.txt"), (now.as_millis() - 1000).to_string()).unwrap();
    let write = |lines: usize| {
        // Long lines: far beyond the general limit for one text of the interface.
        let text = (1..=lines).map(|n| format!("{n} {}\n", "x".repeat(120))).collect::<String>();
        fs::write(folder.join("current.log"), text).unwrap();
    };
    let shown = |view: &View| {
        let page = view.subpage.as_ref().expect("log page");
        page.sections[0]
            .controls
            .iter()
            .find_map(|control| match control {
                ui::Control::LogViewer { text, more_id, actions, .. } => {
                    Some((text.clone(), more_id.is_some(), actions.len()))
                }
                _ => None,
            })
            .unwrap()
    };
    let last = |text: &str| text.lines().last().unwrap().split(' ').next().unwrap().to_owned();

    write(1200);
    call_action(&mut svc, &host, &ctx, "logs.open", None);
    let view = call_view(&mut svc, &host, &ctx);
    assert_eq!(view.refresh_ms, Some(2500));
    let (text, more, latest) = shown(&view);
    assert_eq!((text.lines().count(), last(&text).as_str(), more, latest), (1000, "1200", true, 0));

    // A plain refresh, without any action, brings the new lines.
    write(1300);
    assert!(svc.state.cached_log_view.is_some());
    let view = call_view(&mut svc, &host, &ctx);
    assert_eq!(last(&shown(&view).0), "1300");
    assert_eq!(view.categories.len(), 9);

    call_action(&mut svc, &host, &ctx, "logs.more", None);
    let (text, more, latest) = shown(&call_view(&mut svc, &host, &ctx));
    assert_eq!((text.lines().count(), more, latest), (1300, false, 1));
    call_action(&mut svc, &host, &ctx, "logs.latest", None);
    assert_eq!(shown(&call_view(&mut svc, &host, &ctx)).0.lines().count(), 1000);

    // The settings page never receives the log of a game.
    let settings = json!({ "language": "pt-BR", "directory": null, "native_game": false });
    assert!(call_view(&mut svc, &host, &settings).subpage.is_none());

    call_action(&mut svc, &host, &ctx, "logs.tab", Some("mods"));
    assert_eq!(call_view(&mut svc, &host, &ctx).refresh_ms, Some(6000));
    // A collection link opens even while a log is on screen.
    use tauri_shim::Emitter;
    tauri_shim::app_handle().emit("nexus-collection-request", "collections/linked").unwrap();
    call_view(&mut svc, &host, &ctx);
    assert!(matches!(svc.state.subpage, Some(Subpage::Collection)));
    assert_eq!(svc.state.collection.reference, "collections/linked");
    call_action(&mut svc, &host, &ctx, "dialog.close", None);
    assert_eq!(call_view(&mut svc, &host, &ctx).refresh_ms, None);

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
fn per_game_downloads_claim_waiting_and_hide_history() {
    crate::commands::nexus_downloads::clear_for_test();
    paths::reset_for_test();
    let root = fixture_root("downloads-history");
    let comp = root.join("components/addons/nexus");
    fs::create_dir_all(&comp).unwrap();
    let game_dir = root.join("FakeValheim");
    fs::create_dir_all(game_dir.join("valheim_Data")).unwrap();
    fs::write(game_dir.join("valheim.x86_64"), b"\x7fELFfixture").unwrap();
    fs::write(game_dir.join("valheim_Data/globalgamemanagers"), b"fixture").unwrap();

    let mut svc = Service::new().unwrap();
    // Isolate legacy-library lookups from games registered by other tests.
    let previous_config = std::env::var_os("XDG_CONFIG_HOME");
    #[allow(unused_unsafe)]
    unsafe {
        std::env::set_var("XDG_CONFIG_HOME", root.join("xdg-config"));
    }
    compat::paths::set_component_directory(&comp);
    let host = json!({ "component_directory": comp });
    let ctx = json!({
        "language": "pt-BR",
        "directory": game_dir,
        "native_game": true,
        "game_name": "Valheim"
    });

    // Register Valheim first, then receive an nxm:// link: it must bind to this game.
    let _ = call_view(&mut svc, &host, &ctx);
    let gid = svc.state.active_game_id.clone().unwrap();
    let real_valheim = svc.rt.block_on(api::get_game(&gid)).unwrap().unwrap();
    api::receive_nxm("nxm://valheim/mods/42/files/77?key=k1&expires=9999999999").unwrap();
    for _ in 0..100 {
        if !api::list_downloads().unwrap().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = call_view(&mut svc, &host, &ctx);
    let view = call_view(&mut svc, &host, &ctx);

    // Verify strict per-game download filtering against another game's entries
    let dl_a = crate::commands::nexus_downloads::Download {
        id: "dl-a".into(),
        domain: "valheim".into(),
        mod_id: 10,
        file_id: 1,
        game_id: Some(gid.clone()),
        name: "Valheim Mod A".into(),
        status: "downloading".into(),
        received: 0,
        total: None,
        error: None,
        requirements: None,
        auto_install: false,
        mod_entry_id: None,
        collection: None,
    };
    let dl_b = crate::commands::nexus_downloads::Download {
        id: "dl-b".into(),
        domain: "skyrimspecialedition".into(),
        mod_id: 20,
        file_id: 2,
        game_id: Some("other-game".into()),
        name: "Skyrim Mod B".into(),
        status: "downloading".into(),
        received: 0,
        total: None,
        error: None,
        requirements: None,
        auto_install: false,
        mod_entry_id: None,
        collection: None,
    };
    let dl_c = crate::commands::nexus_downloads::Download {
        id: "dl-c".into(),
        domain: "skyrimspecialedition".into(),
        mod_id: 30,
        file_id: 3,
        game_id: None,
        name: "Unclaimed Skyrim".into(),
        status: "waiting".into(),
        received: 0,
        total: None,
        error: None,
        requirements: None,
        auto_install: false,
        mod_entry_id: None,
        collection: None,
    };
    let dl_d = crate::commands::nexus_downloads::Download {
        id: "dl-d".into(),
        domain: "valheim".into(),
        mod_id: 40,
        file_id: 4,
        game_id: None,
        name: "Unclaimed Valheim".into(),
        status: "waiting".into(),
        received: 0,
        total: None,
        error: None,
        requirements: None,
        auto_install: false,
        mod_entry_id: None,
        collection: None,
    };
    let all = vec![dl_a, dl_b, dl_c, dl_d];
    let filtered = downloads_tab::filter_game_downloads(&all, Some(&real_valheim));
    let filtered_ids: Vec<&str> = filtered.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(filtered_ids, vec!["dl-d", "dl-a"]);
    let mut claimed = api::list_downloads()
        .unwrap()
        .into_iter()
        .find(|d| d.mod_id == 42 && d.file_id == 77)
        .expect("download received");
    if claimed.game_id.is_none() {
        // Ambiguous domain (several Valheim copies): the user starts it for this game.
        api::start_download(&claimed.id, &gid).unwrap();
        claimed = api::list_downloads()
            .unwrap()
            .into_iter()
            .find(|d| d.id == claimed.id)
            .unwrap();
    }
    assert_eq!(claimed.game_id.as_deref(), Some(gid.as_str()));
    assert_ne!(claimed.status, "waiting");
    let dl_cat_json = serde_json::to_string(&view.categories[2]).unwrap();
    assert!(dl_cat_json.contains("Mod 42"));
    assert!(dl_cat_json.contains("status-card"));
    assert!(!dl_cat_json.contains("dl.receive_nxm"));
    assert!(!dl_cat_json.contains("dl.refresh"));

    // Cancel first download -> written to persistent per-game downloads-history.json
    call_action(
        &mut svc,
        &host,
        &ctx,
        &format!("dl.cancel.{}", safe_id(&claimed.id)),
        None,
    );
    // Receive and cancel a second download so we have two distinct history entries
    api::receive_nxm("nxm://valheim/mods/99/files/101?key=k2&expires=9999999999").unwrap();
    let second = api::list_downloads()
        .unwrap()
        .into_iter()
        .find(|d| d.mod_id == 99 && d.file_id == 101)
        .expect("second download");
    if second.game_id.is_none() {
        api::start_download(&second.id, &gid).unwrap();
    }
    call_action(
        &mut svc,
        &host,
        &ctx,
        &format!("dl.cancel.{}", safe_id(&second.id)),
        None,
    );

    let history = api::download_history(&gid);
    assert_eq!(history.len(), 2);

    // Clear live queue to simulate fresh session restart while disk history persists
    crate::commands::nexus_downloads::clear_for_test();
    let restarted = call_view(&mut svc, &host, &ctx);
    let hist_json = serde_json::to_string(&restarted.categories[2]).unwrap();
    assert!(!hist_json.contains("Histórico de downloads"));
    assert!(!hist_json.contains("Mod 42"));
    assert!(!hist_json.contains("Mod 99"));

    crate::commands::nexus_downloads::clear_for_test();
    #[allow(unused_unsafe)]
    unsafe {
        match &previous_config {
            Some(v) => std::env::set_var("XDG_CONFIG_HOME", v),
            None => std::env::remove_var("XDG_CONFIG_HOME"),
        }
    }
    paths::reset_for_test();
    let _ = fs::remove_dir_all(root);
}

#[test]
fn nxm_desktop_matches_binary_checks_exec_target_and_rejects_legacy_binary() {
    let addon_bin = std::path::PathBuf::from("/opt/peligames/addons/nexus/0.1.0/bin/nexus-service");
    let addon_bin_spaces =
        std::path::PathBuf::from("/opt/peli games/addons/nexus/nexus-service");

    let legacy_desktop = "[Desktop Entry]\nType=Application\nName=PeliGames\nExec=/usr/bin/env \"/home/user/.local/share/PeliGames/peligames\" %u\n";
    assert!(!api::nxm_desktop_matches_binary(legacy_desktop, &addon_bin));

    let missing_flag = format!(
        "[Desktop Entry]\nExec=/usr/bin/env {} %u\n",
        crate::core::pelinstall::exec_arg(&addon_bin.to_string_lossy()).unwrap()
    );
    assert!(!api::nxm_desktop_matches_binary(&missing_flag, &addon_bin));

    let valid_desktop = format!(
        "[Desktop Entry]\nExec=/usr/bin/env {} --nxm %u\n",
        crate::core::pelinstall::exec_arg(&addon_bin.to_string_lossy()).unwrap()
    );
    assert!(api::nxm_desktop_matches_binary(&valid_desktop, &addon_bin));

    let valid_spaces = format!(
        "[Desktop Entry]\nExec=/usr/bin/env {} --nxm %u\n",
        crate::core::pelinstall::exec_arg(&addon_bin_spaces.to_string_lossy()).unwrap()
    );
    assert!(api::nxm_desktop_matches_binary(&valid_spaces, &addon_bin_spaces));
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
