//! Launchers in Flatpak, with a fake `flatpak` that never reaches the installed one.
use super::{enabled_tabs, hides, shows, Host};
use peligames_mako::Failure;
use serde_json::json;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

const FLATPAK: &str = "Steam:flatpak::10";

/// A game of a prepared launcher whose sandbox sees no Lossless.dll until `allow` runs.
/// It is the only test that calls the command, so changing PATH does not disturb the others.
fn sandbox(host: &mut Host) -> PathBuf {
    host.context["app_id"] = FLATPAK.into();
    host.context["launch"]["flatpak"] = true.into();
    let bin = host.files.0.join("bin");
    fs::create_dir(&bin).unwrap();
    let command = bin.join("flatpak");
    let script = r#"#!/bin/sh
case "$1 $2" in
"info --show-runtime") echo org.freedesktop.Platform/x86_64/24.08 ;;
run*) for dll; do :; done; [ -z "$dll" ] || [ -e "${0%/*}/allowed" ] ;;
esac
"#;
    fs::write(&command, script).unwrap();
    fs::set_permissions(&command, fs::Permissions::from_mode(0o700)).unwrap();
    let path = std::env::var("PATH").unwrap();
    std::env::set_var("PATH", format!("{}:{path}", bin.display()));
    bin
}

fn allow(bin: &Path) {
    fs::write(bin.join("allowed"), "").unwrap();
}

#[test]
fn a_model_whose_dll_the_sandbox_cannot_read_waits_for_the_steps() {
    let mut host = Host::new();
    let bin = sandbox(&mut host);
    host.act("flatpak.check.primary", "").unwrap();
    host.act("game.enabled", "true").unwrap();
    let folder = host.files.0.join("steam/steamapps/common/Lossless Scaling");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("Lossless.dll"), b"MZfixture").unwrap();
    host.context["launch"]["steam_libraries"] = json!([host.files.0.join("steam")]);

    let error = host.act("advanced.model", "lossless-scaling").unwrap_err();
    assert!(error.contains("Verificar"), "{error}");
    assert_eq!(host.saved().frame_generation_model, "mako-fg");
    let view = host.view();
    shows(&view, "game", &["flatpak.check.primary"]);
    shows(
        &view,
        "advanced",
        &[
            "Falta preparar o launcher",
            "flatpak.check.primary",
            "advanced.dll",
        ],
    );
    hides(&view, "advanced", &["Falta a Lossless.dll"]);

    // Another control is saved and does not lose the choice.
    host.act("game.multiplier", "3").unwrap();
    assert_eq!(host.saved().multiplier, 3);
    assert_eq!(host.saved().frame_generation_model, "mako-fg");

    host.act("flatpak.check.primary", "").unwrap();
    assert_eq!(host.saved().frame_generation_model, "mako-fg");
    // The steps, with the folder of the DLL, open from any tab.
    let view = host.view();
    shows(&view, "game", &["Lossless Scaling:ro", "flatpak.again"]);

    allow(&bin);
    host.act("flatpak.again", "").unwrap();
    let saved = host.saved();
    assert_eq!(saved.frame_generation_model, "lossless-scaling");
    assert_eq!((saved.multiplier, saved.enabled), (3, true));
    let view = host.view();
    hides(&view, "game", &["flatpak.check.primary", "flatpak.again"]);
    hides(&view, "advanced", &["Falta preparar o launcher"]);
}

#[test]
fn a_flatpak_launcher_is_prepared_before_turning_on() {
    let mut host = Host::new();
    host.context["app_id"] = FLATPAK.into();
    host.context["launch"]["flatpak"] = true.into();
    let view = host.view();
    assert_eq!(enabled_tabs(&view), ["game", "usage", "management"]);
    shows(
        &view,
        "game",
        &["flatpak.check.primary", "Precisa de um preparo único."],
    );
    let game = |status| {
        host.service.drafts.update(FLATPAK, |draft| {
            draft.dialog = Some(crate::native::draft::Dialog::Flatpak);
            draft.flatpak = Some(status);
        })
    };
    game(peligames_mako::flatpak::Status {
        missing: Some(Failure::FlatpakSetup),
        commands: vec!["flatpak install --user ./fixture.flatpak".into()],
        release_url: "https://github.com/eugeniosegala/MAKO/releases/tag/render-v5.0.0".into(),
    });
    shows(
        &host.view(),
        "game",
        &["./fixture.flatpak", "flatpak.again", "Baixar a extensão"],
    );
    host.act("flatpak.close", "").unwrap();
    hides(&host.view(), "game", &["flatpak.again"]);
    host.context["app_id"] = "Other:flatpak::10".into();
    shows(&host.view(), "game", &["não funciona com o MAKO"]);
}
