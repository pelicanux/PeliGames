//! What the store shows about one entry: a summary of the catalog and of the installed state.
use super::Overview;
use peligames_addon_kit::{
    catalog::Entry,
    manifest::{Manifest, Target},
};
use semver::Version;

/// The panel description that this interface reads. The packages of the previous interface bring a
/// web page instead.
const NATIVE_UI: &str = "ui/index.native.json";

/// Whether this interface can show this version of an add-on.
pub fn has_native_ui(manifest: &Manifest) -> bool {
    manifest.entrypoints.ui.as_deref() == Some(NATIVE_UI)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// The version in use.
    pub installed: Option<String>,
    pub enabled: bool,
    /// Whether the version in use came from a package of the computer.
    pub local: bool,
    /// The versions kept on disk that this interface can show, the newest first. Choosing another
    /// one would take the add-on out of reach.
    pub versions: Vec<String>,
    /// The newer version that can be downloaded for this system, also over an imported package.
    pub update: Option<String>,
    /// Size of the package for this system; without one there is nothing to install.
    pub download_bytes: Option<u64>,
    /// Whether the add-on in use has a settings panel.
    pub configurable: bool,
}

impl Overview {
    pub fn status(&self, entry: &Entry) -> Status {
        let manifest = &entry.manifest;
        let download_bytes = entry
            .artifacts
            .get(&self.platform)
            .map(|artifact| artifact.bytes);
        let Some(addon) = self.state.addons.get(&manifest.id) else {
            return Status {
                download_bytes,
                ..Default::default()
            };
        };
        let mut versions: Vec<_> = addon
            .versions
            .iter()
            .filter(|(_, version)| has_native_ui(&version.manifest))
            .map(|(version, _)| version.clone())
            .collect();
        versions.sort_by(|a, b| match (Version::parse(a), Version::parse(b)) {
            (Ok(a), Ok(b)) => b.cmp(&a),
            _ => b.cmp(a),
        });
        let installed = addon.selected.clone();
        let local = installed
            .as_ref()
            .and_then(|version| addon.versions.get(version))
            .is_some_and(|version| version.local);
        let update = installed
            .as_deref()
            .filter(|_| download_bytes.is_some())
            .filter(|installed| newer(&manifest.version, installed))
            .map(|_| manifest.version.clone());
        let configurable = self.contributions.iter().any(|item| {
            item.id == manifest.id && item.contribution.target == Target::Settings
        });
        Status {
            enabled: installed.is_some() && addon.enabled,
            installed,
            local,
            versions,
            update,
            download_bytes,
            configurable,
        }
    }
}

fn newer(offered: &str, installed: &str) -> bool {
    match (Version::parse(offered), Version::parse(installed)) {
        (Ok(offered), Ok(installed)) => offered > installed,
        _ => false,
    }
}
