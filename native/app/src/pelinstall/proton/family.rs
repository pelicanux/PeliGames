//! Families of Proton, their versions and the one suggested.
use crate::screens::library::model::collator;
use peligames_desktop::installation::InstalledProton;
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Family {
    Ge,
    CachyOs,
    Wine,
    Steam,
    Others,
}

pub(super) const FAMILIES: [Family; 5] = [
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
        if text.contains("ge-proton") {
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
pub(super) fn newest_first(a: &InstalledProton, b: &InstalledProton) -> Ordering {
    let latest = |proton: &InstalledProton| proton.name.to_lowercase().contains("latest");
    latest(b)
        .cmp(&latest(a))
        .then_with(|| collator("en").compare(&b.name, &a.name))
}

/// The preferred family of the settings, else GE, else the first one. `sorted` is newest first.
pub(super) fn recommended<'a>(
    sorted: &'a [InstalledProton],
    preferred: Option<Family>,
) -> Option<&'a InstalledProton> {
    let newest = |family: Family| sorted.iter().find(|proton| Family::of(proton) == family);
    preferred
        .and_then(newest)
        .or_else(|| newest(Family::Ge))
        .or_else(|| sorted.first())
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
}
