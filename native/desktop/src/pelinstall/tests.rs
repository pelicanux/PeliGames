use super::*;
use std::fs;

struct Fixture {
    root: tempfile::TempDir,
    home: PathBuf,
    services: DesktopServices,
}

/// Creates the prefix silently first, then behaves as the installer of two programs.
const INSTALLER: &str = r#"[ "$1" = wineboot ] && exit 0
mkdir -p "$WINEPREFIX/drive_c/Game"
printf 'MZgame' > "$WINEPREFIX/drive_c/Game/Fixture.exe"
printf 'MZ' > "$WINEPREFIX/drive_c/Game/Editor.exe""#;

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let services = DesktopServices::open(root.path().join("config/PeliGames")).unwrap();
        fs::write(root.path().join("setup.exe"), b"MZinstaller").unwrap();
        Self {
            home: root.path().join("home"),
            services,
            root,
        }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn runner(&self, name: &str, script: &str) -> String {
        let runner = self.file(name);
        fs::create_dir_all(runner.join("bin")).unwrap();
        for (file, script) in [("wine", script), ("wineserver", "exit 0")] {
            let draft = runner.join(file);
            fs::write(&draft, format!("#!/bin/sh\n{script}\n")).unwrap();
            // Written by another process: a test starting a program meanwhile would inherit a
            // descriptor of ours, and the script would be refused as "Text file busy".
            let installed = std::process::Command::new("install")
                .args(["-m", "755"])
                .arg(&draft)
                .arg(runner.join("bin").join(file))
                .status()
                .unwrap();
            assert!(installed.success());
        }
        runner.to_string_lossy().into_owned()
    }

    fn request(&self, name: &str, directory: PathBuf, script: &str) -> Request {
        Request {
            name: name.into(),
            directory,
            file: self.file("setup.exe").to_string_lossy().into_owned(),
            proton: self.runner("runner", script),
            cover: None,
        }
    }

    fn install(&self, request: Request) -> Result<Outcome, String> {
        self.services
            .install_program(&self.home, request, &AtomicBool::new(false))
    }
}

#[test]
fn an_installed_file_is_recognized_by_its_programs_and_by_its_installer() {
    let fixture = Fixture::new();
    let directory = fixture
        .services
        .default_game_folder(&fixture.home, "Fixture")
        .unwrap();
    assert_eq!(directory, fixture.home.join("Games/PeliGames/Fixture"));
    let outcome = fixture
        .install(fixture.request("Fixture", directory.clone(), INSTALLER))
        .unwrap();
    assert_eq!(outcome.programs.len(), 2);
    assert!(outcome.log.unwrap().is_file());

    let services = &fixture.services;
    let by_installer = services
        .installer_matches(&fixture.file("setup.exe"))
        .unwrap();
    assert_eq!(by_installer.len(), 2);
    let game = PathBuf::from(&outcome.programs[0].executable);
    let by_program = services.installer_matches(&game).unwrap();
    assert_eq!(by_program.len(), 1);
    assert_eq!(by_program[0].program, outcome.programs[0]);
    assert_eq!(
        by_program[0].installer.as_deref(),
        Some(&*fixture.file("setup.exe"))
    );
}

#[test]
fn an_installer_without_programs_is_registered_for_its_folder_to_be_reused() {
    let fixture = Fixture::new();
    let services = &fixture.services;
    let directory = services
        .default_game_folder(&fixture.home, "Fixture")
        .unwrap();
    let outcome = fixture
        .install(fixture.request(
            "Fixture",
            directory.clone(),
            "[ \"$1\" = wineboot ] && exit 0\nprintf '[Software\\\\\\\\Uninstall\\\\\\\\Fixture] 1\n' > \"$WINEPREFIX/system.reg\"",
        ))
        .unwrap();
    assert!(outcome.programs.is_empty());
    assert!(services.library().unwrap().is_empty());

    // The same name offers that folder again instead of a second one.
    assert_eq!(
        services
            .default_game_folder(&fixture.home, "Fixture")
            .unwrap(),
        directory
    );
    let removed = services.removed_destination(&directory).unwrap().unwrap();
    assert_eq!(removed.reset_refusal, None);
    services
        .recreate_destination(&fixture.home, &removed, &fixture.file("setup.exe"))
        .unwrap();
    assert!(!directory.exists());
    assert_eq!(services.removed_destination(&directory).unwrap(), None);
    // Nor does it hold the name of the game that is no longer in the library.
    fixture
        .services
        .add_program(
            &fixture.home,
            fixture.request("Fixture", directory, "exit 0"),
        )
        .unwrap();
}

#[test]
fn a_cancelled_installation_leaves_the_library_and_the_folder_as_they_were() {
    let fixture = Fixture::new();
    let directory = fixture
        .services
        .default_game_folder(&fixture.home, "Fixture")
        .unwrap();
    let started = fixture.file("started");
    let script = format!(
        "[ \"$1\" = wineboot ] && exit 0\ntouch '{}'\nsleep 60",
        started.display()
    );
    let request = fixture.request("Fixture", directory.clone(), &script);
    let cancel = AtomicBool::new(false);
    let result = std::thread::scope(|scope| {
        let run = scope.spawn(|| {
            fixture
                .services
                .install_program(&fixture.home, request, &cancel)
        });
        while !started.exists() && !run.is_finished() {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        cancel.store(true, std::sync::atomic::Ordering::Release);
        run.join().unwrap()
    });
    let error = result.unwrap_err();
    assert!(error.contains("cancelada"), "{error}");
    assert!(!directory.exists());
    assert!(fixture.services.installed_programs().unwrap().is_empty());
}

#[test]
fn repairing_renames_the_entry_and_its_existing_shortcuts() {
    let fixture = Fixture::new();
    let services = &fixture.services;
    let request = fixture.request("Fixture", fixture.file("Game"), "exit 9");
    let proton = request.proton.clone();
    let program = services
        .add_program(&fixture.home, request)
        .unwrap()
        .programs
        .remove(0);
    let desktop = fixture.home.join("Desktop");
    let shortcut = services
        .create_desktop_shortcut(&program.id, Some(&desktop))
        .unwrap();
    // The test program is not a launcher, so its shortcuts are rewritten as one.
    let as_launcher = || {
        let text = fs::read_to_string(&shortcut).unwrap();
        let current = std::env::current_exe().unwrap();
        fs::write(
            &shortcut,
            text.replace(&*current.to_string_lossy(), "/opt/PeliGames/peligames"),
        )
        .unwrap();
    };
    as_launcher();
    let found = || {
        services
            .program_shortcuts(&fixture.home, &program.id)
            .unwrap()
    };
    assert_eq!(found().len(), 1);

    let outcome = services
        .repair_program(
            &fixture.home,
            RepairRequest {
                path: program.id.clone(),
                name: "Outro nome".into(),
                proton,
                prefix: program.prefix.clone(),
                executable: program.executable.clone(),
            },
            None,
            &AtomicBool::new(false),
        )
        .unwrap();
    assert_eq!(outcome.warning, None);
    assert_eq!(outcome.log, None);
    assert_eq!(outcome.programs[0].name, "Outro nome");

    assert_eq!(
        services.update_program_shortcuts(&fixture.home, &program.id),
        Ok(1)
    );
    assert!(
        fs::read_to_string(&shortcut)
            .unwrap()
            .contains("Name=Outro nome\n")
    );
    assert!(
        services
            .remove_program_shortcuts(&fixture.home, "peligames:missing")
            .is_err()
    );

    // The launcher changed place while the disk of the game was not mounted.
    as_launcher();
    fs::remove_file(&program.executable).unwrap();
    let foreign = desktop.join("foreign.desktop");
    fs::write(&foreign, "[Desktop Entry]\nExec=peligames --launch-game /other.exe\n").unwrap();
    let launcher = Path::new("/home/u/.local/share/PeliGames/peligames");
    services.redirect_program_shortcuts(&fixture.home, launcher);
    let text = fs::read_to_string(&shortcut).unwrap();
    assert!(text.contains(&format!("Exec=\"{}\" --launch-game", launcher.display())));
    assert!(text.contains("Name=Outro nome\n"));
    assert!(fs::read_to_string(&foreign).unwrap().contains("Exec=peligames "));
}

#[test]
fn a_draft_cover_is_saved_with_the_game_it_was_found_for() {
    let fixture = Fixture::new();
    let draft = Arc::new(DraftArtwork::new().unwrap());
    let cover = draft.root().join("portrait.png");
    image::RgbaImage::from_pixel(2, 3, image::Rgba([10, 20, 30, 255]))
        .save(&cover)
        .unwrap();
    let mut request = fixture.request("Fixture", fixture.file("Game"), "exit 9");
    request.cover = Some(Cover::Draft(draft, cover.to_string_lossy().into_owned()));
    let outcome = fixture
        .services
        .add_program(&fixture.home, request)
        .unwrap();
    assert_eq!(outcome.warning, None);
    let saved = fixture
        .services
        .installed_programs()
        .unwrap()
        .remove(0)
        .cover
        .unwrap();
    assert_eq!(outcome.programs[0].cover.as_ref(), Some(&saved));
    assert!(!cover.exists());
    assert!(Path::new(&saved).is_file());
}
