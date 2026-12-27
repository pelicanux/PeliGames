//! Package format of this system and the commands that install it, apart from running them.

pub fn distro_format(content: &str) -> Option<&'static str> {
    let mut id = String::new();
    let mut like = String::new();
    for line in content.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value
            .trim()
            .trim_matches(|c| c == '"' || c == '\'')
            .to_ascii_lowercase();
        match key.trim() {
            "ID" => id = value,
            "ID_LIKE" => like = value,
            _ => {}
        }
    }
    std::iter::once(id.as_str())
        .chain(like.split_whitespace())
        .find_map(|family| match family {
            "debian" | "ubuntu" => Some(".deb"),
            "nobara"
            | "fedora"
            | "rhel"
            | "centos"
            | "opensuse"
            | "opensuse-tumbleweed"
            | "opensuse-leap"
            | "suse"
            | "sles" => Some(".rpm"),
            _ => None,
        })
}

/// The format of an installed package, or an empty one when the system does not tell.
pub fn system_format(os_release: &str, exists: impl Fn(&str) -> bool) -> &'static str {
    distro_format(os_release).unwrap_or_else(|| {
        match (exists("/usr/bin/rpm"), exists("/usr/bin/dpkg")) {
            (true, false) => ".rpm",
            (false, true) => ".deb",
            _ => "",
        }
    })
}

pub fn package_matches_format(name: &str, format: &str) -> bool {
    matches!(format, ".rpm" | ".deb" | ".appimage") && name.to_ascii_lowercase().ends_with(format)
}

/// A package manager and its arguments; the package path comes after them.
pub type InstallerPlan = (&'static str, &'static [&'static str]);

pub fn installer_plan(format: &str, exists: impl Fn(&str) -> bool) -> Option<InstallerPlan> {
    let plans: &[InstallerPlan] = match format {
        ".deb" => &[
            ("/usr/bin/apt-get", &["install", "-y", "--"]),
            ("/usr/bin/dpkg", &["-i", "--"]),
        ],
        ".rpm" => &[
            ("/usr/bin/dnf", &["install", "-y", "--"]),
            (
                "/usr/bin/zypper",
                &["--non-interactive", "install", "--allow-unsigned-rpm", "--"],
            ),
            ("/usr/bin/rpm", &["-Uvh", "--"]),
        ],
        _ => return None,
    };
    plans.iter().copied().find(|(program, _)| exists(program))
}

/// `pkexec` reserves 126 and 127 for a refused and an unavailable authorization.
pub fn installation_result(code: Option<i32>) -> Result<(), String> {
    match code {
        Some(0) => Ok(()),
        Some(126) => Err("authCancelled".into()),
        Some(127) => Err("pkexecFailed".into()),
        _ => Err("packageInstallFailed".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_distribution_decides_the_format_before_the_tools_it_has() {
        assert_eq!(
            distro_format("ID=nobara\nID_LIKE=\"rhel fedora\""),
            Some(".rpm")
        );
        assert_eq!(
            distro_format("ID=linuxmint\nID_LIKE=\"ubuntu debian\""),
            Some(".deb")
        );
        assert_eq!(distro_format("ID=arch"), None);
        assert_eq!(
            system_format("ID=ubuntu", |path| path.ends_with("rpm")),
            ".deb"
        );
        assert_eq!(
            system_format("ID=arch", |path| path.ends_with("rpm")),
            ".rpm"
        );
        assert_eq!(
            system_format("ID=arch", |path| path.ends_with("dpkg")),
            ".deb"
        );
        // Both tools, or none, say nothing about how the launcher was installed.
        assert_eq!(system_format("ID=arch", |_| true), "");
        assert_eq!(system_format("", |_| false), "");
    }

    #[test]
    fn each_format_uses_the_first_package_manager_available() {
        let program = |format, available: &'static str| {
            installer_plan(format, |path| path.ends_with(available)).map(|(program, _)| program)
        };
        assert_eq!(program(".rpm", "dnf"), Some("/usr/bin/dnf"));
        assert_eq!(program(".rpm", "zypper"), Some("/usr/bin/zypper"));
        assert_eq!(program(".deb", "dpkg"), Some("/usr/bin/dpkg"));
        assert_eq!(program(".deb", "dnf"), None);
        assert_eq!(program(".appimage", "dnf"), None);
        // `--` keeps a file name from being read as an option.
        for format in [".deb", ".rpm"] {
            let (_, arguments) = installer_plan(format, |_| true).unwrap();
            assert_eq!(arguments.last(), Some(&"--"));
        }
    }
}
