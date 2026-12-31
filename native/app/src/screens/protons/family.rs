//! Families of Proton, their versions and the one suggested, the same for every installer.
use crate::screens::library::model::collator;
use peligames_desktop::{DesktopServices, installation::InstalledProton};
use std::{cmp::Ordering, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Family {
    Ge,
    CachyOs,
    Wine,
    Steam,
    Others,
}

pub(crate) const FAMILIES: [Family; 5] = [
    Family::Ge,
    Family::CachyOs,
    Family::Wine,
    Family::Steam,
    Family::Others,
];

impl Family {
    pub fn of(proton: &InstalledProton) -> Self {
        let name = proton.name.to_lowercase();
        let text = format!("{name} {}", proton.path.to_lowercase());
        let numbered = name
            .strip_prefix("proton")
            .and_then(|rest| rest.chars().next())
            .is_some_and(|next| next.is_whitespace() || next.is_ascii_digit());
        // GE builds are named `GE-ProtonN` by their author and `Proton-GE Latest` by installers.
        if text.contains("ge-proton") || text.contains("proton-ge") {
            Self::Ge
        } else if text.contains("cachyos") {
            Self::CachyOs
        } else if name.starts_with("wine ") || name.starts_with("wine-") {
            Self::Wine
        } else if text.contains("steamapps/common") || numbered || name.contains("experimental") {
            Self::Steam
        } else {
            Self::Others
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Ge => "GE",
            Self::CachyOs => "CachyOS",
            Self::Wine => "Wine",
            Self::Steam => "Steam",
            Self::Others => "Outros",
        }
    }

    pub fn preferred(setting: Option<&str>) -> Option<Self> {
        match setting? {
            "cachyos-proton" => Some(Self::CachyOs),
            "ge-proton" => Some(Self::Ge),
            _ => None,
        }
    }
}

/// "Latest" builds first, then the highest version number in the name.
pub(crate) fn newest_first(a: &InstalledProton, b: &InstalledProton) -> Ordering {
    let latest = |proton: &InstalledProton| proton.name.to_lowercase().contains("latest");
    latest(b)
        .cmp(&latest(a))
        .then_with(|| collator("en").compare(&b.name, &a.name))
}

/// The preferred family of the settings, else GE, else Steam's Proton Experimental, else the
/// first one. `sorted` is newest first.
pub(crate) fn recommended<'a>(
    sorted: &'a [InstalledProton],
    preferred: Option<Family>,
) -> Option<&'a InstalledProton> {
    let newest = |family: Family| sorted.iter().find(|proton| Family::of(proton) == family);
    let experimental = |proton: &&InstalledProton| {
        Family::of(proton) == Family::Steam && proton.name.to_lowercase().contains("experimental")
    };
    preferred
        .and_then(newest)
        .or_else(|| newest(Family::Ge))
        .or_else(|| sorted.iter().find(experimental))
        .or_else(|| sorted.first())
}

/// No GE build is installed and the settings ask for no other family that is.
pub(crate) fn ge_missing(installed: &[InstalledProton], preferred: Option<Family>) -> bool {
    let has = |family: Family| installed.iter().any(|proton| Family::of(proton) == family);
    !has(Family::Ge) && !preferred.is_some_and(has)
}

/// What is installed, with the suggested one first.
pub(crate) fn installed(
    services: &DesktopServices,
    home: &Path,
) -> Result<Vec<InstalledProton>, String> {
    let mut installed = services.installation_runners(home)?;
    let preferred = services.preferred_proton_family().ok().flatten();
    suggested_first(&mut installed, Family::preferred(preferred.as_deref()));
    Ok(installed)
}

fn suggested_first(installed: &mut [InstalledProton], preferred: Option<Family>) {
    let mut sorted = installed.to_vec();
    sorted.sort_by(newest_first);
    if let Some(best) = recommended(&sorted, preferred)
        && let Some(index) = installed.iter().position(|proton| proton.path == best.path)
    {
        installed[..=index].rotate_right(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proton(name: &str, path: &str) -> InstalledProton {
        InstalledProton {
            name: name.into(),
            path: path.into(),
            managed_by_peligames: false,
        }
    }

    #[core::prelude::v1::test]
    fn families_follow_the_name_and_the_folder() {
        let family = |name, path| Family::of(&proton(name, path));
        assert_eq!(family("GE-Proton10-4", "/c/GE-Proton10-4"), Family::Ge);
        assert_eq!(family("Proton-GE Latest", "/c/Proton-GE Latest"), Family::Ge);
        assert_eq!(family("proton-cachyos-10", "/c/x"), Family::CachyOs);
        assert_eq!(family("Wine 10.1", "/usr"), Family::Wine);
        assert_eq!(family("Proton 9.0", "/x"), Family::Steam);
        assert_eq!(family("Meu", "/s/steamapps/common/Meu"), Family::Steam);
        assert_eq!(family("Proton-tkg", "/x"), Family::Others);
    }

    #[core::prelude::v1::test]
    fn the_suggestion_is_the_newest_of_the_preferred_family() {
        let installed = {
            let mut list = vec![
                proton("GE-Proton9-27", "/ge9"),
                proton("GE-Proton10-4", "/ge10"),
                proton("GE-Proton Latest", "/latest"),
                proton("proton-cachyos-10", "/cachy"),
            ];
            list.sort_by(newest_first);
            list
        };
        let path = |preferred| recommended(&installed, preferred).unwrap().path.as_str();
        assert_eq!(path(None), "/latest");
        assert_eq!(path(Some(Family::CachyOs)), "/cachy");
        assert_eq!(installed[1].path, "/cachy");
        assert_eq!(
            installed[2..]
                .iter()
                .map(|p| p.path.as_str())
                .collect::<Vec<_>>(),
            ["/ge10", "/ge9"]
        );
    }

    #[core::prelude::v1::test]
    fn a_ge_build_named_by_an_installer_is_suggested_before_older_ones() {
        let mut installed = vec![
            proton("GE-Proton11-7-Rework", "/c/GE-Proton11-7-Rework"),
            proton("Proton-GE Latest", "/c/Proton-GE Latest"),
            proton("Proton - Experimental", "/s/steamapps/common/Proton - Experimental"),
        ];
        installed.sort_by(newest_first);
        assert_eq!(recommended(&installed, None).unwrap().name, "Proton-GE Latest");
        assert!(!ge_missing(&installed, None));
    }

    #[core::prelude::v1::test]
    fn without_ge_the_suggestion_is_proton_experimental_of_steam() {
        let mut installed = vec![
            proton("proton-cachyos-10", "/c/proton-cachyos-10"),
            proton("Proton 9.0", "/s/steamapps/common/Proton 9.0"),
            proton("Proton - Experimental", "/s/steamapps/common/Proton - Experimental"),
        ];
        installed.sort_by(newest_first);
        let name = |preferred| recommended(&installed, preferred).unwrap().name.as_str();
        assert_eq!(name(None), "Proton - Experimental");
        assert!(ge_missing(&installed, None));
        // A family chosen in the settings and installed needs no GE.
        assert_eq!(name(Some(Family::CachyOs)), "proton-cachyos-10");
        assert!(!ge_missing(&installed, Some(Family::CachyOs)));
        // Chosen GE in the settings changes nothing while no GE is installed.
        assert_eq!(name(Some(Family::Ge)), "Proton - Experimental");
        assert!(ge_missing(&installed, Some(Family::Ge)));
        // Neither GE nor Experimental: the first one, still without GE.
        assert_eq!(recommended(&installed[..1], None).unwrap().path, installed[0].path);
        assert!(ge_missing(&[], None));
    }

    #[core::prelude::v1::test]
    fn the_suggestion_comes_first_and_the_others_keep_their_order() {
        let mut list = ["cachyos-11.0", "DW-Proton Latest", "GE-Proton11-3", "GE-Proton11-20"]
            .map(|name| proton(name, name));
        suggested_first(&mut list, None);
        let names: Vec<_> = list.iter().map(|proton| proton.name.as_str()).collect();
        assert_eq!(names, ["GE-Proton11-20", "cachyos-11.0", "DW-Proton Latest", "GE-Proton11-3"]);
    }
}
