//! Builds each package from small stand-in executables and inspects the result. Nothing is
//! installed: upgrades run against package databases in a temporary folder.
//!
//! The AppImage test needs the runtime that `packaging/appimage.sh` asks for, so it only runs
//! with `--ignored`.
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// Libraries the launcher links to on Linux, as `readelf -d` lists them.
const LINKED: [&str; 8] = [
    "gio-2.0", "gobject-2.0", "glib-2.0", "lzma", "asound", "xcb", "xkbcommon", "xkbcommon-x11",
];
/// Opened while running; the package has to ask for them.
const OPENED: [(&str, &str); 12] = [
    ("libvulkan1", "libvulkan.so.1"),
    ("libwayland-client0", "libwayland-client.so.0"),
    ("libdrm2", "libdrm.so.2"),
    ("libgbm1", "libgbm.so.1"),
    ("libva2", "libva.so.2"),
    ("libva-drm2", "libva-drm.so.2"),
    ("libx11-6", "libX11.so.6"),
    ("libxext6", "libXext.so.6"),
    ("libxfixes3", "libXfixes.so.3"),
    ("libxrandr2", "libXrandr.so.2"),
    ("libxdamage1", "libXdamage.so.1"),
    ("libxcomposite1", "libXcomposite.so.1"),
];
/// Files both system packages install besides the licenses.
const SYSTEM_FILES: [&str; 10] = [
    "/opt/PeliGames/peligames",
    "/opt/PeliGames/pelinstall",
    "/usr/bin/peligames",
    "/usr/bin/pelinstall",
    "/usr/share/applications/PeliGames.desktop",
    "/usr/share/applications/pelinstall.desktop",
    "/usr/share/icons/hicolor/32x32/apps/peligames.png",
    "/usr/share/icons/hicolor/128x128/apps/peligames.png",
    "/usr/share/icons/hicolor/256x256/apps/peligames.png",
    "/usr/share/icons/hicolor/scalable/apps/peligames.svg",
];
const LICENSES: &str = "/usr/lib/PeliGames/licenses/";

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn run(command: &mut Command) -> String {
    let output = command.output().unwrap_or_else(|error| panic!("{command:?}: {error}"));
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{command:?}\n{text}{errors}");
    text
}

/// `rpm` exists on the host, not in the Ubuntu container (see `packaging/rpm.sh`).
fn rpm() -> Command {
    if Command::new("rpm").arg("--version").output().is_ok() {
        return Command::new("rpm");
    }
    let mut command = Command::new("distrobox-host-exec");
    command.arg("rpm");
    command
}

/// The launcher version, read independently from the scripts.
fn version() -> String {
    let manifest = fs::read_to_string(repository().join("native/Cargo.toml")).unwrap();
    let package = manifest.split("[workspace.package]").nth(1).unwrap();
    let line = package.lines().find(|line| line.starts_with("version")).unwrap();
    line.split('"').nth(1).unwrap().to_string()
}

/// A temporary folder with stand-in executables and a copy of what the scripts read.
struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Fixture {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("peligames-packages-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for folder in ["bin", "out", "project/native/app/assets/shell"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        let fixture = Self(root);
        let project = fixture.path("project");
        run(Command::new("cp").arg("-r").arg(repository().join("packaging")).arg(&project));
        run(Command::new("cp").arg("-r").arg(repository().join("licenses")).arg(&project));
        for file in ["LICENSE", "native/Cargo.toml", "native/app/assets/shell/peligames.svg"] {
            fs::copy(repository().join(file), project.join(file)).unwrap();
        }
        let _ = fs::remove_dir_all(project.join("licenses/generated"));
        fs::create_dir_all(project.join("licenses/generated")).unwrap();
        fs::write(project.join("licenses/generated/Rust-Dependencies.txt"), "stand-in").unwrap();
        fs::write(project.join("licenses/AUDIT.md"), "private").unwrap();

        let source = fixture.path("stand-in.c");
        let code = "#include <stdio.h>\nint main(int c, char **v) { printf(\"stand-in %s\", c > 1 ? v[1] : \"\"); }\n";
        fs::write(&source, code).unwrap();
        for (name, libraries) in [("peligames", &LINKED[..]), ("pelinstall", &[])] {
            run(Command::new("cc")
                .arg(&source)
                .arg("-o")
                .arg(fixture.path("bin").join(name))
                .arg("-Wl,--no-as-needed")
                .args(libraries.iter().map(|library| format!("-l{library}"))));
        }
        fixture
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn build(&self, format: &str) -> PathBuf {
        run(Command::new("bash")
            .arg(self.path("project/packaging").join(format!("{format}.sh")))
            .args([self.path("bin"), self.path("out")]));
        let built: Vec<_> =
            fs::read_dir(self.path("out")).unwrap().map(|entry| entry.unwrap().path()).collect();
        assert_eq!(built.len(), 1, "{built:?}");
        built.into_iter().next().unwrap()
    }
}

/// The rule of installed launchers, 0.5.5 included, for a file they can install.
fn accepted_by_updater(package: &Path, format: &str) {
    let name = package.file_name().unwrap().to_str().unwrap().to_ascii_lowercase();
    assert!(name.ends_with(format), "{name}");
    assert!(name.contains("amd64") || name.contains("x86_64"), "{name}");
}

fn system_files_are_complete(files: &BTreeSet<String>) {
    for file in SYSTEM_FILES {
        assert!(files.contains(file), "{file} ausente");
    }
    let others: Vec<_> = files
        .iter()
        .filter(|file| !SYSTEM_FILES.contains(&file.as_str()) && !file.starts_with(LICENSES))
        .collect();
    assert!(others.is_empty(), "{others:?}");
    licenses_are_complete(files.iter().filter_map(|file| file.strip_prefix(LICENSES)));
}

fn licenses_are_complete<'a>(files: impl Iterator<Item = &'a str>) {
    let files: BTreeSet<_> = files.collect();
    for file in ["PeliGames-GPL-3.0.txt", "README.md", "generated/Rust-Dependencies.txt"] {
        assert!(files.contains(file), "{file} ausente");
    }
    assert!(!files.contains("AUDIT.md"));
}

#[test]
fn deb_has_the_launcher_and_replaces_the_previous_release() {
    let fixture = Fixture::new("deb");
    let package = fixture.build("deb");
    let version = version();
    assert_eq!(package.file_name().unwrap().to_str().unwrap(), format!("PeliGames_{version}_amd64.deb"));
    accepted_by_updater(&package, ".deb");

    let field = |name: &str| {
        run(Command::new("dpkg-deb").arg("--field").arg(&package).arg(name)).trim().to_string()
    };
    assert_eq!(field("Package"), "peligames");
    assert_eq!(field("Version"), version);
    assert_eq!(field("Architecture"), "amd64");
    let depends = field("Depends");
    let names: BTreeSet<_> =
        depends.split(", ").map(|dependency| dependency.split(' ').next().unwrap()).collect();
    for (package, _) in OPENED {
        assert!(names.contains(package), "{package} ausente: {depends}");
    }
    for package in ["libc6", "libglib2.0-0t64", "libasound2t64", "libxkbcommon-x11-0", "libsecret-tools"] {
        assert!(names.contains(package), "{package} ausente: {depends}");
    }
    assert!(!depends.contains("webkit") && !depends.contains("gtk"), "{depends}");

    let listing = run(Command::new("dpkg-deb").arg("--contents").arg(&package));
    let mut files = BTreeSet::new();
    for line in listing.lines() {
        assert!(line.contains(" root/root "), "{line}");
        assert!(line.starts_with("drwxr-xr-x") || line.starts_with("-rw"), "{line}");
        let path = &line[line.find(" ./").unwrap() + 2..];
        if !path.ends_with('/') {
            files.insert(path.to_string());
        }
    }
    system_files_are_complete(&files);

    // The previous release, with a file that the new one no longer has.
    let old = fixture.path("old");
    for file in ["opt/PeliGames/peligames", "usr/bin/peligames", "usr/lib/PeliGames/licenses/Frontend.txt"] {
        fs::create_dir_all(old.join(file).parent().unwrap()).unwrap();
        fs::write(old.join(file), "old").unwrap();
    }
    fs::create_dir_all(old.join("DEBIAN")).unwrap();
    fs::write(
        old.join("DEBIAN/control"),
        "Package: peligames\nVersion: 0.5.5\nArchitecture: amd64\nMaintainer: x\nDescription: x\n",
    )
    .unwrap();
    let old_package = fixture.path("old.deb");
    run(Command::new("dpkg-deb").arg("--build").args([&old, &old_package]));
    let system = fixture.path("system");
    for folder in ["var/lib/dpkg/info", "var/lib/dpkg/updates"] {
        fs::create_dir_all(system.join(folder)).unwrap();
    }
    fs::write(system.join("var/lib/dpkg/status"), "").unwrap();
    for package in [&old_package, &package] {
        run(Command::new("dpkg")
            .arg(format!("--root={}", system.display()))
            .args(["--force-not-root", "--force-depends", "--force-bad-path", "--install"])
            .arg(package));
    }
    assert_ne!(fs::read(system.join("opt/PeliGames/peligames")).unwrap(), b"old");
    assert!(!system.join("usr/lib/PeliGames/licenses/Frontend.txt").exists());
    let status = fs::read_to_string(system.join("var/lib/dpkg/status")).unwrap();
    assert_eq!(status.matches("Package: ").count(), 1, "{status}");
    assert!(status.contains(&format!("Version: {version}")), "{status}");
}

#[test]
fn rpm_has_the_launcher_and_replaces_the_previous_release() {
    let fixture = Fixture::new("rpm");
    let package = fixture.build("rpm");
    let version = version();
    assert_eq!(package.file_name().unwrap().to_str().unwrap(), format!("PeliGames-{version}-1.x86_64.rpm"));
    accepted_by_updater(&package, ".rpm");

    let query = |arguments: &[&str]| run(rpm().arg("-qp").args(arguments).arg(&package));
    assert_eq!(
        query(&["--qf", "%{NAME} %{VERSION} %{RELEASE} %{ARCH} %{EPOCHNUM} %{LICENSE}"]),
        format!("peligames {version} 1 x86_64 0 GPL-3.0-only")
    );
    let requires = query(&["--requires"]);
    for (_, library) in OPENED {
        assert!(requires.contains(&format!("{library}()(64bit)")), "{library} ausente:\n{requires}");
    }
    for needed in ["libgio-2.0.so.0()(64bit)", "libasound.so.2()(64bit)", "libxkbcommon-x11.so.0()(64bit)", "/usr/bin/secret-tool"] {
        assert!(requires.contains(needed), "{needed} ausente:\n{requires}");
    }
    assert!(!requires.contains("webkit") && !requires.contains("gtk"), "{requires}");
    assert!(query(&["--provides"]).contains("peli-games"));
    assert!(query(&["--obsoletes"]).contains("peli-games"));

    let mut files = BTreeSet::new();
    for line in query(&["--qf", "[%{FILEMODES:perms} %{FILEUSERNAME} %{FILENAMES}\n]"]).lines() {
        let mut parts = line.splitn(3, ' ');
        let (mode, owner, path) = (parts.next().unwrap(), parts.next().unwrap(), parts.next().unwrap());
        assert_eq!(owner, "root", "{line}");
        if mode.starts_with('d') {
            assert!(path.contains("PeliGames"), "pasta do sistema no pacote: {path}");
        } else {
            files.insert(path.to_string());
        }
    }
    system_files_are_complete(&files);

    // Same script and layout with the version of the previous release.
    let old = Fixture::new("rpm-old");
    let manifest = old.path("project/native/Cargo.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, text.replacen(&format!("\"{version}\""), "\"0.5.5\"", 1)).unwrap();
    let old_package = old.build("rpm");
    let database = fixture.path("database");
    fs::create_dir(&database).unwrap();
    for package in [&old_package, &package] {
        run(rpm()
            .arg("--dbpath")
            .arg(&database)
            .args(["--justdb", "--nodeps", "--noscripts", "--nosignature", "-U"])
            .arg(package));
    }
    let installed = run(rpm().arg("--dbpath").arg(&database).args(["-qa", "--qf", "%{NAME} %{VERSION}\n"]));
    assert_eq!(installed, format!("peligames {version}\n"));
}

#[test]
#[ignore = "needs the AppImage runtime"]
fn appimage_runs_extracted_with_its_own_libraries() {
    let fixture = Fixture::new("appimage");
    let package = fixture.build("appimage");
    assert_eq!(package.file_name().unwrap(), "PeliGames-x86_64.AppImage");
    accepted_by_updater(&package, ".appimage");

    // What installed launchers do with an update, before starting `app/AppRun`.
    let folder = fixture.path("installed");
    fs::create_dir(&folder).unwrap();
    run(Command::new(&package).arg("--appimage-extract").current_dir(&folder));
    let app = folder.join("app");
    fs::rename(folder.join("squashfs-root"), &app).unwrap();
    assert!(app.join("AppRun").is_file());
    assert_eq!(run(Command::new(app.join("AppRun")).arg("--install")), "stand-in --install");
    assert_eq!(run(Command::new(app.join("usr/bin/pelinstall")).arg("x")), "stand-in x");

    for entry in ["PeliGames.desktop", "peligames.png", ".DirIcon"] {
        assert!(app.join(entry).is_file(), "{entry} ausente");
    }
    let bundled: BTreeSet<_> = fs::read_dir(app.join("usr/lib"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.contains(".so"))
        .collect();
    assert!(bundled.contains("libgio-2.0.so.0") && bundled.contains("libxkbcommon-x11.so.0"), "{bundled:?}");
    for system in ["libc.so.6", "libasound.so.2", "libxcb.so.1", "libz.so.1"] {
        assert!(!bundled.contains(system), "{system}");
    }
    let resolved = run(Command::new("ldd").arg(app.join("usr/bin/peligames")));
    for name in &bundled {
        let line = resolved.lines().find(|line| line.trim_start().starts_with(name.as_str())).unwrap();
        assert!(line.contains("/usr/bin/../lib/") || line.contains("app/usr/lib/"), "{line}");
    }
    let licenses = run(Command::new("find").arg(".").args(["-type", "f"]).current_dir(app.join(&LICENSES[1..])));
    licenses_are_complete(licenses.lines().filter_map(|file| file.strip_prefix("./")));
    let notices = fs::read_dir(app.join("usr/share/doc")).unwrap().count();
    assert!(notices > 0 && notices <= bundled.len());
    assert!(app.join("usr/share/common-licenses/LGPL-2.1").is_file());
}

#[test]
fn desktop_entries_are_valid() {
    let folder = repository().join("packaging/linux");
    run(Command::new("desktop-file-validate")
        .args([folder.join("PeliGames.desktop"), folder.join("pelinstall.desktop")]));
}

/// Launchers up to 0.5.5 must see the first native release as an update.
#[test]
fn version_is_newer_than_the_last_webkit_release() {
    let parts: Vec<u32> = version().split('.').map(|part| part.parse().unwrap()).collect();
    assert!(parts > vec![0, 5, 5], "{parts:?}");
}
