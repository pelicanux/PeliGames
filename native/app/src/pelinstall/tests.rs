//! The whole assistant through real clicks, over a private profile and a fake runner.
use super::*;
// The glob above also brings `gpui::test`, which expands to this one.
use core::prelude::v1::test;
use gpui::{Modifiers, TestAppContext, VisualTestContext};
use peligames_desktop::pelinstall::Request;
use std::{fs, os::unix::fs::PermissionsExt, path::Path};

/// Creates the prefix silently first, then behaves as the installer of two programs.
const INSTALLER: &str = r#"[ "$1" = wineboot ] && exit 0
mkdir -p "$WINEPREFIX/drive_c/Game"
printf 'MZgame' > "$WINEPREFIX/drive_c/Game/Fixture.exe"
printf 'MZ' > "$WINEPREFIX/drive_c/Game/Editor.exe""#;

struct Fixture {
    root: PathBuf,
    services: DesktopServices,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Fixture {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("pelinstall-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("home")).unwrap();
        fs::write(root.join("setup.exe"), b"MZinstaller").unwrap();
        let services = DesktopServices::open(root.join("config/PeliGames")).unwrap();
        let bin = root.join("runner/bin");
        fs::create_dir_all(&bin).unwrap();
        for (file, script) in [("wine", INSTALLER), ("wineserver", "exit 0")] {
            fs::write(bin.join(file), format!("#!/bin/sh\n{script}\n")).unwrap();
            fs::set_permissions(bin.join(file), fs::Permissions::from_mode(0o755)).unwrap();
        }
        Self { root, services }
    }

    fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    fn text(&self, name: &str) -> String {
        self.root.join(name).to_string_lossy().into_owned()
    }

    /// Adds the fixture file to the library, without opening the assistant.
    fn add(&self) -> Program {
        let request = Request {
            name: "Fixture".into(),
            directory: self.root.join("Game"),
            file: self.text("setup.exe"),
            proton: self.text("runner"),
            cover: None,
        };
        self.services
            .add_program(&self.home(), request)
            .unwrap()
            .programs
            .remove(0)
    }

    fn open<'a>(
        &self,
        file: Result<Option<PathBuf>, String>,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Assistant>, &'a mut VisualTestContext) {
        cx.update(crate::widgets::input::init);
        let installer = Installer {
            home: self.home(),
            services: self.services.clone(),
            file,
        };
        let preferences = Preferences {
            reduce_motion: true,
            language: "pt-BR".into(),
            ..Preferences::default()
        };
        cx.update(|cx| theme::install(&preferences, cx));
        let (view, cx) = cx
            .add_window_view(|window, cx| Assistant::new(installer, preferences, window, cx));
        cx.simulate_resize(size(px(560.), px(720.)));
        view.update(cx, |assistant, _| {
            // Covers come from the network, which tests never use.
            let names = ["Fixture", "Outro"].map(|name| (name.to_owned(), None));
            assistant.covers = Arc::new(CoverSearch::known(names));
        });
        cx.run_until_parked();
        (view, cx)
    }

    fn open_file<'a>(
        &self,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Assistant>, &'a mut VisualTestContext) {
        self.open(Ok(Some(self.root.join("setup.exe"))), cx)
    }
}

fn click(target: &'static str, cx: &mut VisualTestContext) {
    let bounds = |cx: &mut VisualTestContext| {
        cx.debug_bounds(target)
            .unwrap_or_else(|| panic!("{target} is not in the window"))
    };
    let mut place = bounds(cx);
    let height = cx.update(|window, _| window.viewport_size().height);
    if place.bottom() > height {
        // Steps taller than the window scroll.
        cx.simulate_event(gpui::ScrollWheelEvent {
            position: point(px(280.), px(400.)),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), -height)),
            ..Default::default()
        });
        cx.run_until_parked();
        place = bounds(cx);
    }
    cx.simulate_click(place.center(), Modifiers::default());
    cx.run_until_parked();
}

/// The game reached the library without anything to report.
fn assert_done(view: &Entity<Assistant>, cx: &mut VisualTestContext) {
    view.read_with(cx, |assistant, _| {
        assert_eq!(assistant.error, None);
        assert_eq!(assistant.step, Step::Done);
    });
}

fn step(view: &Entity<Assistant>, cx: &mut VisualTestContext) -> Step {
    view.read_with(cx, |assistant, _| assistant.step)
}

fn type_name(view: &Entity<Assistant>, name: &str, cx: &mut VisualTestContext) {
    let input = view.read_with(cx, |assistant, _| assistant.name.clone());
    input.update(cx, |input, cx| input.set_content(name.into(), cx));
    cx.run_until_parked();
}

/// Goes from the first step to the review with the default folder.
fn review(
    fixture: &Fixture,
    view: &Entity<Assistant>,
    start: &'static str,
    cx: &mut VisualTestContext,
) {
    click(start, cx);
    type_name(view, "Fixture", cx);
    click("installer-next", cx);
    assert_eq!(step(view, cx), Step::Location);
    click("installer-next", cx);
    assert_eq!(step(view, cx), Step::Location, "a folder must be chosen");
    click("installer-default-folder", cx);
    click("installer-next", cx);
    view.update(cx, |assistant, cx| {
        assistant.proton.value = fixture.text("runner");
        cx.notify();
    });
    cx.run_until_parked();
    click("installer-next", cx);
    assert_eq!(step(view, cx), Step::Review);
}

#[gpui::test]
fn closing_with_choices_made_asks_first(cx: &mut TestAppContext) {
    let fixture = Fixture::new("exit");
    let (view, cx) = fixture.open(Err("Arquivo inválido.".into()), cx);
    assert!(cx.debug_bounds("installer-error").is_some());
    click("installer-add", cx);
    assert_eq!(step(&view, cx), Step::Name);
    assert!(cx.debug_bounds("installer-choose-file").is_some());
    type_name(&view, "Fixture", cx);
    click("installer-next", cx);
    assert_eq!(step(&view, cx), Step::Name, "no file was chosen");

    click("installer-close", cx);
    click("installer-question-cancel", cx);
    assert!(cx.debug_bounds("installer-question").is_none());
    click("installer-close", cx);
    click("installer-question-accept", cx);
    assert!(cx.windows().is_empty());
}

#[gpui::test]
fn adding_registers_the_file_in_the_reserved_folder(cx: &mut TestAppContext) {
    let fixture = Fixture::new("add");
    let (view, cx) = fixture.open_file(cx);
    review(&fixture, &view, "installer-add", cx);
    click("installer-start", cx);
    assert_done(&view, cx);
    assert!(cx.debug_bounds("installer-play").is_some());
    let programs = fixture.services.installed_programs().unwrap();
    assert_eq!(programs.len(), 1);
    let folder = fixture.home().join("Games/PeliGames/Fixture");
    assert_eq!(Path::new(&programs[0].prefix), folder);
    view.read_with(cx, |assistant, _| {
        assert_eq!(assistant.error, None);
        assert_eq!(assistant.chosen.as_ref(), Some(&programs[0].id));
    });
}

#[gpui::test]
fn leaving_releases_the_folder_that_was_only_reserved(cx: &mut TestAppContext) {
    let fixture = Fixture::new("release");
    let (view, cx) = fixture.open_file(cx);
    review(&fixture, &view, "installer-install", cx);
    let folder = fixture.home().join("Games/PeliGames/Fixture");
    assert!(folder.is_dir());
    click("installer-close", cx);
    click("installer-question-accept", cx);
    assert!(!folder.exists());
}

#[gpui::test]
fn installing_asks_which_executable_stays(cx: &mut TestAppContext) {
    let fixture = Fixture::new("install");
    let (view, cx) = fixture.open_file(cx);
    review(&fixture, &view, "installer-install", cx);
    click("installer-start", cx);
    view.read_with(cx, |assistant, _| {
        assert_eq!(assistant.error, None);
        assert!(assistant.choosing);
        assert_eq!(assistant.chosen, None, "discovery only recommends");
        assert_eq!(assistant.programs.len(), 2);
    });
    click("installer-confirm-program", cx);
    assert!(view.read_with(cx, |assistant, _| assistant.choosing));
    click("installer-program-1", cx);
    let chosen = view.read_with(cx, |assistant, _| assistant.programs[1].clone());
    click("installer-confirm-program", cx);
    view.read_with(cx, |assistant, _| {
        assert!(!assistant.choosing);
        assert_eq!(assistant.error, None);
        assert_eq!(assistant.programs.len(), 1);
        assert_eq!(assistant.programs[0].executable, chosen.executable);
    });
    assert_eq!(fixture.services.installed_programs().unwrap().len(), 1);
}

#[gpui::test]
fn a_known_file_offers_its_entry_and_repairs_it(cx: &mut TestAppContext) {
    let fixture = Fixture::new("repair");
    let program = fixture.add();
    let (view, cx) = fixture.open(Ok(Some(program.executable.clone().into())), cx);
    assert!(cx.debug_bounds("installer-entry").is_some());
    click("installer-repair", cx);
    assert_eq!(step(&view, cx), Step::Proton);
    click("installer-next", cx);
    assert_eq!(step(&view, cx), Step::Review);
    type_name(&view, "Outro", cx);

    // A shortcut that appeared after the review changes what would be done with it.
    let desktop = fixture.home().join("Desktop");
    fs::create_dir_all(&desktop).unwrap();
    fs::write(
        desktop.join("game.desktop"),
        format!(
            "[Desktop Entry]\nExec=\"/opt/peligames\" --launch-game \"{}\"\n",
            program.id
        ),
    )
    .unwrap();
    click("installer-start", cx);
    assert_eq!(step(&view, cx), Step::Review);
    assert!(cx.debug_bounds("installer-error").is_some());
    assert!(cx.debug_bounds("installer-update-shortcut").is_some());

    click("installer-shortcut", cx);
    click("installer-start", cx);
    assert_done(&view, cx);
    assert!(cx.debug_bounds("installer-shortcut-removed").is_some());
    assert!(!desktop.join("game.desktop").exists());
    assert_eq!(
        fixture.services.installed_programs().unwrap()[0].name,
        "Outro"
    );
}

#[gpui::test]
fn removing_the_entry_shows_what_was_uninstalled(cx: &mut TestAppContext) {
    let fixture = Fixture::new("uninstall");
    let program = fixture.add();
    let (view, cx) = fixture.open(Ok(Some(program.executable.clone().into())), cx);
    click("installer-uninstall", cx);
    view.update(cx, |assistant, cx| {
        assistant.edit_uninstall(|modal| {
            modal.remove_prefix = true;
            modal.remove_settings = true;
        });
        cx.notify();
    });
    cx.run_until_parked();
    click("uninstall-confirm", cx);
    assert_eq!(step(&view, cx), Step::Removed);
    view.read_with(cx, |assistant, _| assert_eq!(assistant.error, None));
    assert!(fixture.services.installed_programs().unwrap().is_empty());
    assert!(!Path::new(&program.prefix).exists());
    // Nothing is left to discard.
    click("installer-close", cx);
    assert!(cx.windows().is_empty());
}

#[gpui::test]
fn a_folder_left_by_a_removed_game_is_only_recreated_when_acknowledged(cx: &mut TestAppContext) {
    let fixture = Fixture::new("reuse");
    let outside = fixture.root.join("setup.exe");
    let folder = fixture.home().join("Games/PeliGames/Fixture");
    let request = Request {
        name: "Fixture".into(),
        directory: folder.clone(),
        file: outside.to_string_lossy().into_owned(),
        proton: fixture.text("runner"),
        cover: None,
    };
    let home = fixture.home();
    let program = fixture
        .services
        .add_program(&home, request)
        .unwrap()
        .programs
        .remove(0);
    fixture
        .services
        .remove_peligames_library_entry(&program.id)
        .unwrap();
    fs::write(folder.join("save.dat"), b"save").unwrap();

    let (view, cx) = fixture.open_file(cx);
    review(&fixture, &view, "installer-add", cx);
    click("installer-start", cx);
    assert!(cx.debug_bounds("installer-reuse-dialog").is_some());
    click("installer-reuse-cancel", cx);
    assert_eq!(step(&view, cx), Step::Review);
    assert!(folder.join("save.dat").exists());

    click("installer-start", cx);
    click("installer-recreate", cx);
    assert!(folder.join("save.dat").exists(), "not acknowledged yet");
    click("installer-acknowledge", cx);
    click("installer-recreate", cx);
    assert_done(&view, cx);
    assert!(!folder.join("save.dat").exists());
    assert_eq!(fixture.services.installed_programs().unwrap().len(), 1);
}

#[gpui::test]
fn settings_are_saved_without_touching_the_other_preferences(cx: &mut TestAppContext) {
    let fixture = Fixture::new("settings");
    let (view, cx) = fixture.open(Ok(None), cx);
    let saved = Preferences {
        sidebar_collapsed: Some(true),
        ..Preferences::default()
    };
    fixture.services.save_preferences(&saved).unwrap();
    click("installer-settings", cx);
    click("installer-scale-plus", cx);
    let preferences = fixture.services.preferences().unwrap();
    assert_eq!(preferences.scale, 1.1);
    assert_eq!(preferences.sidebar_collapsed, Some(true));

    let titlebar = cx.debug_bounds("installer-titlebar").unwrap();
    assert_eq!(titlebar.size.height, px(window_size::TITLEBAR));
    click("installer-language", cx);
    click("installer-language-en", cx);
    view.read_with(cx, |assistant, _| {
        assert_eq!(assistant.text("install"), "Install");
    });
    cx.simulate_keystrokes("escape");
    assert!(cx.debug_bounds("installer-settings-menu").is_none());
}
