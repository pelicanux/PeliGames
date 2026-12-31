use super::*;

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("peligames-appimage-{name}-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&folder).unwrap();
        Self(folder.canonicalize().unwrap())
    }
    fn layout(&self) -> Layout {
        let desktop = self.0.join("Desktop");
        fs::create_dir_all(&desktop).unwrap();
        let profile = self.0.join("config/PeliGames");
        Layout::new(self.0.join("share"), self.0.join("bin"), Some(desktop), profile)
    }
    /// A stand-in AppImage, whose runtime only answers `--appimage-extract`.
    fn image(&self, name: &str, version: &str) -> PathBuf {
        self.program(
            name,
            &format!(
                "[ \"$1\" = --appimage-extract ] || exit 1\nmkdir squashfs-root\necho run > squashfs-root/AppRun\necho {version} > squashfs-root/version"
            ),
        )
    }
    /// Written by another process: a test starting a program meanwhile would inherit a
    /// descriptor of ours, and the script would be refused as "Text file busy".
    fn program(&self, name: &str, script: &str) -> PathBuf {
        let draft = self.0.join("draft");
        fs::write(&draft, format!("#!/bin/sh\n{script}\n")).unwrap();
        let path = self.0.join("Downloads").join(name);
        let installed = Command::new("install")
            .args(["-D", "-m", "755"])
            .args([&draft, &path])
            .status();
        assert!(installed.unwrap().success());
        path
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap().trim().to_owned()
}

fn shortcut(path: &Path, exec: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("[Desktop Entry]\nType=Application\nExec={exec}\n")).unwrap();
}

fn no_staging_left(layout: &Layout) -> bool {
    fs::read_dir(layout.root())
        .unwrap()
        .all(|file| !file.unwrap().file_name().to_string_lossy().starts_with('.'))
}

fn opens(command: &Path) -> Result<(), String> {
    assert!(is_file(command));
    Ok(())
}

#[test]
fn installing_extracts_the_appimage_with_its_command_and_menu_entries() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("install");
    let layout = folder.layout();
    fs::create_dir_all(&layout.bin).unwrap();
    fs::write(layout.bin.join("PeliGames.AppImage"), "0.3.2").unwrap();
    symlink("PeliGames.AppImage", layout.bin.join("peligames")).unwrap();
    let source = folder.image("PeliGames-x86_64.AppImage", "1");

    let command = install(&source, &layout, b"<svg/>", &opens).unwrap();
    assert_eq!(command, layout.command());
    let app = layout.root().join("app");
    assert_eq!(read(app.join("version")), "1");
    assert!(read(&command).contains(&format!("exec '{}' \"$@\"", app.join("AppRun").display())));
    assert_eq!(fs::metadata(&command).unwrap().permissions().mode() & 0o777, 0o755);
    assert_eq!(fs::read_link(layout.bin.join("peligames")).unwrap(), command);
    assert!(!source.exists() && !layout.bin.join("PeliGames.AppImage").exists());
    assert_eq!(read(layout.icon()), "<svg/>");
    let menu = read(layout.applications().join("PeliGames.desktop"));
    assert!(menu.contains(&format!("Exec=\"{}\"\n", command.display())) && !menu.contains("MimeType"));
    let installer = read(layout.applications().join("pelinstall.desktop"));
    assert!(installer.contains("--install %f\n") && installer.contains("application/x-msi;"));
    // Only the launcher appears in the menu of the system.
    assert!(installer.ends_with("\nNoDisplay=true") && !menu.contains("NoDisplay"));
    // The names the windows identify themselves by, or they would show no icon.
    for (entry, window) in [(&menu, "PeliGames"), (&installer, "pelinstall")] {
        assert!(entry.lines().any(|line| line == format!("StartupWMClass={window}")));
    }
    assert!(no_staging_left(&layout));

    // Installing again keeps the version it replaced.
    install(&folder.image("again.AppImage", "2"), &layout, b"<svg/>", &opens).unwrap();
    assert_eq!(read(app.join("version")), "2");
    assert_eq!(read(layout.root().join("app.previous/version")), "1");
}

#[test]
fn a_failed_installation_changes_nothing_and_keeps_the_appimage() {
    let folder = Folder::new("failure");
    let layout = folder.layout();
    let broken = folder.program("broken.AppImage", "echo sem espaço >&2; exit 1");
    let error = install(&broken, &layout, b"", &opens).unwrap_err();
    assert_eq!(error, "Não foi possível extrair o AppImage: sem espaço");
    assert!(broken.is_file() && no_staging_left(&layout));
    assert!(!layout.command().exists() && !layout.applications().exists());

    // One without contents is refused too, and an installed version survives it.
    install(&folder.image("PeliGames.AppImage", "1"), &layout, b"", &opens).unwrap();
    let empty = folder.program("empty.AppImage", "mkdir squashfs-root");
    assert!(install(&empty, &layout, b"", &opens).is_err());
    assert_eq!(read(layout.root().join("app/version")), "1");
    assert!(empty.is_file() && no_staging_left(&layout));

    // The menu could not be written: the file stays, so the person can try again.
    let blocked = folder.image("blocked.AppImage", "2");
    fs::remove_dir_all(layout.applications()).unwrap();
    fs::write(layout.applications(), "").unwrap();
    assert!(install(&blocked, &layout, b"", &opens).is_err());
    assert!(blocked.is_file());
}

#[test]
fn an_installed_copy_that_does_not_open_keeps_the_appimage() {
    let folder = Folder::new("start");
    let layout = folder.layout();
    let image = folder.image("PeliGames.AppImage", "1");
    fs::create_dir_all(&layout.bin).unwrap();
    let old = layout.bin.join("PeliGames.AppImage");
    fs::write(&old, "0.3.2").unwrap();
    let refused = |_: &Path| Err("permission denied".into());
    let error = install(&image, &layout, b"", &refused).unwrap_err();
    assert_eq!(error, "permission denied");
    assert!(image.is_file() && old.is_file());

    // The same file installs once the copy can open.
    install(&image, &layout, b"", &opens).unwrap();
    assert!(!image.exists() && !old.exists());
}

#[test]
fn the_terminal_command_of_the_user_is_never_replaced() {
    let folder = Folder::new("command");
    let layout = folder.layout();
    fs::create_dir_all(&layout.bin).unwrap();
    fs::write(layout.bin.join("peligames"), "own").unwrap();
    install(&folder.image("PeliGames.AppImage", "1"), &layout, b"", &opens).unwrap();
    assert_eq!(read(layout.bin.join("peligames")), "own");
    let removal = Removal::installed(&layout).unwrap();
    assert!(!removal.paths().contains(&layout.bin.join("peligames")));
}

#[test]
fn only_entries_of_an_opened_appimage_leave_the_menu() {
    let folder = Folder::new("menu");
    let layout = folder.layout();
    let entry = |name: &str| layout.applications().join(name);
    let installed = exec(&layout.command());
    shortcut(&entry("peligames-appimage.desktop"), "\"/home/u/Downloads/PeliGames.AppImage\" %u");
    shortcut(&entry("pelinstall-appimage.desktop"), &format!("{installed} --install %f"));
    shortcut(&entry("other.desktop"), "\"/home/u/Downloads/Other.AppImage\"");
    remove_loose_entries(&layout);
    assert!(!entry("peligames-appimage.desktop").exists());
    assert!(entry("pelinstall-appimage.desktop").exists() && entry("other.desktop").exists());
}

fn exec(command: &Path) -> String {
    crate::desktop_shortcuts::exec_arg(&command.to_string_lossy()).unwrap()
}

#[test]
fn a_removal_lists_only_what_belongs_to_the_installation() {
    let folder = Folder::new("removal");
    let layout = folder.layout();
    let command = install(&folder.image("PeliGames.AppImage", "1"), &layout, b"", &opens).unwrap();
    let desktop = folder.0.join("Desktop");
    let game = desktop.join("game.desktop");
    shortcut(&game, &format!("{} --launch-game \"/games/a.exe\"", exec(&command)));
    shortcut(&desktop.join("package.desktop"), "\"/usr/bin/peligames\" --launch-game a");
    let longer = exec(&command.with_file_name("peligames-other"));
    shortcut(&desktop.join("longer.desktop"), &longer);
    symlink(&game, desktop.join("link.desktop")).unwrap();

    let mut expected = vec![
        layout.root(),
        layout.bin.join("peligames"),
        layout.applications().join("PeliGames.desktop"),
        layout.applications().join("pelinstall.desktop"),
        game,
    ];
    expected.sort();
    let removal = Removal::installed(&layout).unwrap();
    assert_eq!(removal.paths(), expected);

    // No process has this id, so the helper does not wait.
    assert!(removal.command(i32::MAX as u32).status().unwrap().success());
    assert!(expected.iter().all(|path| fs::symlink_metadata(path).is_err()));
    assert!(desktop.join("package.desktop").exists() && desktop.join("longer.desktop").exists());
    assert_ne!(removal, Removal::installed(&layout).unwrap());
}

#[test]
fn removing_an_opened_appimage_keeps_the_installed_one() {
    let folder = Folder::new("loose");
    let layout = folder.layout();
    install(&folder.image("PeliGames.AppImage", "1"), &layout, b"", &opens).unwrap();
    let image = folder.image("PeliGames.AppImage", "2");
    let game = folder.0.join("Desktop/game.desktop");
    shortcut(&game, &format!("{} --launch-game a", exec(&image)));
    let removal = Removal::loose(&layout, &image).unwrap();
    assert_eq!(removal.paths(), [game, image.clone()]);

    let link = folder.0.join("link.AppImage");
    symlink(&image, &link).unwrap();
    assert!(Removal::loose(&layout, &link).is_err());
    assert!(Removal::loose(&layout, &folder.0.join("gone.AppImage")).is_err());
}

#[test]
fn a_removal_takes_paths_literally_and_does_not_follow_links() {
    let folder = Folder::new("literal $(touch unsafe)");
    let layout = folder.layout();
    let kept = folder.0.join("games/keep");
    fs::create_dir_all(kept.parent().unwrap()).unwrap();
    fs::write(&kept, "keep").unwrap();
    fs::create_dir_all(layout.root()).unwrap();
    symlink(kept.parent().unwrap(), layout.root().join("linked")).unwrap();
    let removal = Removal::installed(&layout).unwrap();
    assert!(removal.command(i32::MAX as u32).status().unwrap().success());
    assert!(!layout.root().exists() && kept.exists());
}

#[test]
fn the_old_icon_folder_leaves_once_the_menu_has_the_new_icon() {
    let folder = Folder::new("icon");
    let layout = folder.layout();
    let old = layout.data.join("peligames");
    let fill = |target: &Path| {
        fs::create_dir_all(target).unwrap();
        for name in ["appimage-icon.svg", "appimage-icon.png"] {
            fs::write(target.join(name), "").unwrap();
        }
    };
    fill(&old);
    register(&layout, b"<svg/>").unwrap();
    assert!(!old.exists());
    let menu = read(layout.applications().join("PeliGames.desktop"));
    assert!(menu.contains(&format!("Icon={}\n", layout.icon().display())) && layout.icon().is_file());

    // Files of the user's own stay, and a link may lead anywhere.
    fill(&old);
    fs::write(old.join("own"), "").unwrap();
    register(&layout, b"<svg/>").unwrap();
    assert!(old.join("own").is_file() && !old.join("appimage-icon.svg").exists());
    fs::remove_dir_all(&old).unwrap();
    let elsewhere = folder.0.join("elsewhere");
    fill(&elsewhere);
    symlink(&elsewhere, &old).unwrap();
    register(&layout, b"<svg/>").unwrap();
    assert!(elsewhere.join("appimage-icon.svg").is_file());
}

#[test]
fn a_profile_inside_the_installation_refuses_to_install_and_to_remove() {
    let folder = Folder::new("overlap");
    let layout = folder.layout();
    let image = folder.image("PeliGames.AppImage", "1");
    let root = layout.root();
    symlink(folder.0.join("share"), folder.0.join("linked")).unwrap();
    // The same folder, one inside it that does not exist yet, and the same through a link.
    for profile in [
        root.clone(),
        root.join("settings/profile"),
        folder.0.join("linked/PeliGames"),
    ] {
        let overlapping = Layout {
            profile,
            ..layout.clone()
        };
        assert!(install(&image, &overlapping, b"", &opens).unwrap_err().contains("XDG"));
        assert!(image.is_file() && !root.exists());
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("accounts.json"), "keep").unwrap();
        assert!(Removal::installed(&overlapping).unwrap_err().contains("XDG"));
        fs::remove_dir_all(&root).unwrap();
    }
    // Neighbours with similar names are apart.
    let apart = Layout {
        profile: folder.0.join("share/PeliGames-profile"),
        ..layout
    };
    install(&image, &apart, b"", &opens).unwrap();
    assert!(Removal::installed(&apart).is_ok());
}

#[test]
fn entries_take_the_name_of_their_window_and_replace_the_old_ones() {
    let folder = Folder::new("names");
    let layout = folder.layout();
    let old = ["peligames-appimage.desktop", "pelinstall-appimage.desktop"];
    for name in old {
        shortcut(&layout.applications().join(name), &exec(&layout.command()));
    }
    register(&layout, b"<svg/>").unwrap();
    let mut files: Vec<_> = fs::read_dir(layout.applications()).unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
    files.sort();
    assert_eq!(files, ["PeliGames.desktop", "pelinstall.desktop"]);
}
