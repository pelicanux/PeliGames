//! OpenBattlenet, the native Linux client for Battle.net games of the openbnet project: the
//! installed program, and the package of its latest release that suits this system. Errors are
//! the codes of [`crate::launcher_updates`].
use crate::launcher_updates::{self as releases, Current, Downloaded, Progress, Repository, UpdateInfo};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::AtomicBool,
};

const PROGRAM: &str = "openbattlenet";
/// Any release is newer than a program that is not installed.
const MISSING: &str = "0.0.0";

fn repository() -> Repository {
    Repository {
        releases: "https://api.github.com/repos/GloriousEggroll/openbnet/releases?per_page=30".into(),
        downloads: "https://github.com/GloriousEggroll/openbnet/releases/download/".into(),
    }
}

/// The distribution release that a package was built for.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Build {
    format: &'static str,
    /// Part of the name of its packages.
    mark: String,
}

impl Build {
    fn of_this_system() -> Option<Self> {
        // The system of an image cannot be changed by its package manager.
        if Path::new("/run/ostree-booted").exists() {
            return None;
        }
        Self::parse(&fs::read_to_string("/etc/os-release").unwrap_or_default())
    }

    fn parse(os_release: &str) -> Option<Self> {
        let version = os_release.lines().find_map(|line| line.strip_prefix("VERSION_ID="))?;
        let version = version.trim().trim_matches(['"', '\'']);
        if version.is_empty() {
            return None;
        }
        let format = releases::distro_format(os_release)?;
        let mark = match format {
            ".rpm" => format!(".fc{version}."),
            ".deb" => format!(".ubuntu{version}_"),
            _ => return None,
        };
        Some(Self { format, mark })
    }

    fn current(&self, installed: Option<&str>) -> Current {
        Current {
            version: installed.unwrap_or(MISSING).into(),
            format: self.format,
            appimage: false,
            experimental: false,
        }
    }

    /// Leaves only the package made for this system.
    fn keep(&self, info: &mut UpdateInfo) {
        info.packages.retain(|package| package.name.contains(&self.mark));
        info.preferred = info.packages.first().map(|package| package.id);
    }
}

/// The installed program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub program: PathBuf,
    /// Unknown when no package of the system owns the program.
    pub version: Option<String>,
}

pub fn installed() -> Option<Installed> {
    let program = std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|folder| folder.join(PROGRAM))
        .find(|path| path.is_file())?;
    Some(Installed { program, version: package_version() })
}

fn package_version() -> Option<String> {
    let queries: [(&str, &[&str]); 3] = [
        ("rpm", &["-q", "--qf", "%{VERSION}", PROGRAM]),
        ("dpkg-query", &["-W", "-f", "${Version}", PROGRAM]),
        ("pacman", &["-Q", PROGRAM]),
    ];
    queries.into_iter().find_map(|(manager, arguments)| {
        let output = Command::new(manager)
            .args(arguments)
            .env_remove("LD_LIBRARY_PATH")
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|output| output.status.success())?;
        released_version(&String::from_utf8_lossy(&output.stdout))
    })
}

/// `openbattlenet 0.1.1-1` and `0.1.1-1~ubuntu26.04` are the release 0.1.1.
fn released_version(answer: &str) -> Option<String> {
    let version = answer.split_whitespace().last()?.split(['-', '~']).next()?;
    semver::Version::parse(version).ok().map(|version| version.to_string())
}

/// The latest release. It has no package when none was made for this system.
pub async fn check(installed: Option<&Installed>) -> Result<UpdateInfo, String> {
    let build = Build::of_this_system();
    let version = installed.and_then(|installed| installed.version.as_deref());
    let current = match &build {
        Some(build) => build.current(version),
        None => Build { format: "", mark: String::new() }.current(version),
    };
    let mut info = releases::check(&repository(), &current).await?;
    match build {
        Some(build) => build.keep(&mut info),
        None => info.packages.clear(),
    }
    Ok(info)
}

/// Downloads the package `id` that [`check`] offered to `folder`, checks it and installs it with
/// the package manager, which asks for the password. `installing` is called in between.
pub async fn install(
    id: u64,
    installed: Option<&Installed>,
    folder: &Path,
    cancel: &AtomicBool,
    emit: &(dyn Fn(Progress) + Sync),
    installing: impl FnOnce(),
) -> Result<(), String> {
    let build = Build::of_this_system().ok_or("noPackage")?;
    let current = build.current(installed.and_then(|installed| installed.version.as_deref()));
    let package: Downloaded =
        releases::download(&repository(), &current, id, folder, cancel, emit).await?;
    installing();
    releases::install_system_package(build.format, &package)?;
    // Left behind, the package only takes space until the next installation.
    let _ = releases::clear(folder);
    Ok(())
}

/// Opens the client, which goes on after the launcher closes.
pub fn open(program: &Path) -> Result<(), String> {
    let mut command = Command::new(program);
    crate::appimage::outside_appimage(&mut command);
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("{}: {error}", program.display()))?;
    // Collected when it ends, so it does not stay as a zombie.
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher_updates::Package;

    fn build(os_release: &str) -> Option<(&'static str, String)> {
        Build::parse(os_release).map(|build| (build.format, build.mark))
    }

    #[test]
    fn the_package_is_the_one_of_the_distribution_release() {
        let nobara = "ID=nobara\nID_LIKE=\"rhel centos fedora\"\nVERSION_ID=\"44\"\n";
        assert_eq!(build(nobara), Some((".rpm", ".fc44.".into())));
        let ubuntu = "VERSION_ID=\"26.04\"\nID=ubuntu\nID_LIKE=debian\n";
        assert_eq!(build(ubuntu), Some((".deb", ".ubuntu26.04_".into())));
        assert_eq!(build("ID=arch\n"), None);
        assert_eq!(build("ID=cachyos\nID_LIKE=arch\nVERSION_ID=1\n"), None);

        let names = [
            "openbattlenet-0.1.1-1.fc44.x86_64.rpm",
            "openbattlenet-0.1.1-1.fc45.x86_64.rpm",
            "openbattlenet_0.1.1-1.ubuntu26.04_amd64.deb",
        ];
        let offered = |os_release: &str| {
            let mut info = UpdateInfo {
                current: MISSING.into(),
                latest: Some("v0.1.1".into()),
                available: true,
                notes: String::new(),
                packages: (1..).zip(names).map(|(id, name)| Package {
                    id,
                    name: name.into(),
                    size: 1,
                    browser_download_url: String::new(),
                    digest: None,
                }).collect(),
                preferred: Some(1),
                appimage: false,
                format: String::new(),
                experimental: false,
            };
            Build::parse(os_release).unwrap().keep(&mut info);
            info.preferred
        };
        assert_eq!(offered(nobara), Some(1));
        assert_eq!(offered(&nobara.replace("44", "45")), Some(2));
        assert_eq!(offered(ubuntu), Some(3));
        assert_eq!(offered("ID=fedora\nVERSION_ID=43\n"), None);
    }

    #[test]
    fn the_package_managers_tell_the_release() {
        for answer in ["0.1.1", "0.1.1-1~ubuntu26.04", "0.1.1-1.ubuntu26.04", "openbattlenet 0.1.1-1\n"] {
            assert_eq!(released_version(answer).as_deref(), Some("0.1.1"), "{answer}");
        }
        assert_eq!(released_version(""), None);
    }

    /// `cargo test -p peligames-core real_release -- --ignored --nocapture`
    #[test]
    #[ignore = "asks GitHub"]
    fn the_real_release_has_a_package_for_this_system() {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let build = Build::parse(&std::env::var("OS_RELEASE").unwrap()).unwrap();
        let mut info =
            runtime.block_on(releases::check(&repository(), &build.current(None))).unwrap();
        build.keep(&mut info);
        println!("{:?} {:?}", info.latest, info.package());
        assert!(info.available && info.package().is_some_and(|package| package.digest.is_some()));
    }
}
