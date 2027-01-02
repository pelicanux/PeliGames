//! Existing add-on catalog and package transactions, independent of the GUI host.
pub mod catalog;
mod download;
#[path = "../../../launch-runtime/src/host_version.rs"]
mod host_version;
mod install;
pub mod local;
mod native;
mod status;
use crate::paths::layout;
pub use download::{Progress, download};
pub use host_version::ADDON_HOST_VERSION;
pub use install::{CANCELLED, Cancel, install};
pub use status::{Status, has_native_ui};
use peligames_addon_kit::{
    catalog::{Catalog, Entry},
    manifest::Manifest,
    package,
    registry::{State, Store},
    runtime::ServiceHost,
    ui::{self, UiContribution},
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
#[derive(Clone)]
pub struct Overview {
    pub catalog: Catalog,
    pub catalog_warning: bool,
    pub mangohud_installed: bool,
    pub state: State,
    pub platform: String,
    pub host_version: String,
    pub contributions: Vec<UiContribution>,
    /// Store pages that the installed packages bring with them, by add-on.
    pub pages: std::collections::BTreeMap<String, peligames_addon_kit::storefront::Presentation>,
}
impl Overview {
    /// Store entries retain delisted installed packages, exactly as navigation.ts.
    pub fn entries(&self) -> Vec<Entry> {
        let mut entries = self.catalog.addons.clone();
        for (id, installed) in &self.state.addons {
            let manifest = installed
                .selected
                .as_ref()
                .and_then(|v| installed.versions.get(v))
                .or_else(|| installed.versions.values().next())
                .map(|v| &v.manifest);
            if let Some(manifest) = manifest {
                if !entries.iter().any(|e| e.manifest.id == *id) {
                    entries.push(Entry {
                        presentation: None,
                        manifest: manifest.clone(),
                        artifacts: Default::default(),
                    });
                }
            }
        }
        for entry in &mut entries {
            if entry.presentation.is_none() {
                entry.presentation = self.pages.get(&entry.manifest.id).cloned();
            }
        }
        entries
    }
}
pub enum Operation {
    /// Setting `Cancel` stops it while it downloads, and nothing changes.
    Install(String, Cancel),
    Enable(String, bool),
    Select(String, String),
    Remove(String),
    Import(PathBuf, String),
    Complete,
}
pub struct Manager {
    root: PathBuf,
    host: String,
    platform: String,
    gate: tokio::sync::Mutex<()>,
    services: ServiceHost,
}
impl Manager {
    pub fn new(root: PathBuf, host: String) -> Self {
        Self {
            root,
            host,
            platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
            gate: tokio::sync::Mutex::new(()),
            services: ServiceHost::default(),
        }
    }
    /// Executable that add-ons name when they register external links.
    pub fn with_launcher(mut self, launcher: Option<PathBuf>) -> Self {
        self.services = self.services.with_launcher(launcher);
        self
    }
    /// Hands an external link to the add-on that registered it.
    pub async fn open_link(
        &self,
        id: &str,
        link: &str,
    ) -> Result<(), peligames_addon_kit::runtime::Error> {
        peligames_addon_kit::runtime::open_link(
            self.store(),
            id,
            link,
            &self.host,
            &self.platform,
            std::time::Duration::from_secs(20),
        )
        .await
    }
    fn store(&self) -> Store {
        Store {
            packages: layout::join(&self.root, layout::ADDON_PACKAGES),
            state_file: layout::join(&self.root, layout::ADDON_STATE),
        }
    }
    fn read(&self) -> Result<Overview, String> {
        let state = self.store().read()?;
        let (catalog, catalog_warning) =
            catalog::load_at(&layout::join(&self.root, layout::ADDON_CATALOG))?;
        let contributions = ui::contributions(&state, &self.host, &self.platform);
        let pages = catalog::package_pages(&self.store().packages, &state);
        Ok(Overview {
            pages,
            catalog,
            catalog_warning,
            mangohud_installed: crate::mangohud_runtime::mangohud_status().installed,
            state,
            platform: self.platform.clone(),
            host_version: self.host.clone(),
            contributions,
        })
    }
    pub async fn snapshot(&self) -> Result<Overview, String> {
        let _guard = self.gate.lock().await;
        self.store().recover()?;
        self.read()
    }
    pub async fn refresh_catalog(&self) -> Result<Catalog, String> {
        let bytes = catalog::fetch().await?;
        let _guard = self.gate.lock().await;
        catalog::publish_at(&layout::join(&self.root, layout::ADDON_CATALOG), &bytes)
    }
    pub fn inspect(&self, path: &Path) -> Result<local::Plan, String> {
        local::inspect(
            path.to_str().ok_or("Invalid package path")?,
            &self.host,
            &self.platform,
        )
    }
    pub async fn run(
        &self,
        operation: Operation,
        progress: Arc<dyn Fn(Progress) + Send + Sync>,
    ) -> Result<Overview, String> {
        let _lock = self.gate.lock().await;
        let store = self.store();
        store.recover()?;
        self.services
            .reconcile(&store.read()?)
            .await
            .map_err(|e| e.to_string())?;
        match operation {
            Operation::Install(id, cancel) => {
                install(
                    store.clone(),
                    self.read()?.catalog,
                    vec![id],
                    self.host.clone(),
                    self.platform.clone(),
                    progress,
                    cancel,
                )
                .await?;
            }
            Operation::Enable(id, enabled) => {
                store.enable(&id, enabled, &self.host, &self.platform)?;
            }
            Operation::Select(id, version) => {
                store.select(&id, &version, &self.host, &self.platform)?;
            }
            Operation::Remove(id) => {
                let before = store.read()?;
                if let Some(addon) = before.addons.get(&id) {
                    if addon.enabled {
                        store.enable(&id, false, &self.host, &self.platform)?;
                        self.services
                            .reconcile(&store.read()?)
                            .await
                            .map_err(|e| e.to_string())?;
                    }
                    // Removal preserves files installed in games; SDK consumer pins still apply.
                    for version in addon.versions.keys() {
                        store.remove(&id, version)?;
                    }
                }
            }
            Operation::Import(path, sha256) => {
                let bytes = local::read(path.to_str().ok_or("Invalid package path")?)?;
                let receipt = package::prepare_local(
                    &store.packages,
                    &bytes,
                    &sha256,
                    &self.host,
                    &self.platform,
                )?;
                store.register(&[receipt], &self.host, &self.platform)?;
            }
            Operation::Complete => {
                store.complete_selection()?;
            }
        }
        let overview = self.read()?;
        self.services
            .reconcile(&overview.state)
            .await
            .map_err(|e| e.to_string())?;
        Ok(overview)
    }
}
pub fn category(manifest: &Manifest) -> &'static str {
    use peligames_addon_kit::manifest::{Category, Target};
    match &manifest.category {
        Some(Category::FrameGeneration) => "frame-generation",
        Some(Category::Captures) => "captures",
        Some(Category::Mods) => "mods",
        None if manifest
            .contributions
            .iter()
            .any(|c| c.target == Target::GameFrameGeneration) =>
        {
            "frame-generation"
        }
        None if manifest
            .contributions
            .iter()
            .any(|c| c.target == Target::GameCaptures) =>
        {
            "captures"
        }
        _ => "mods",
    }
}

#[cfg(test)]
mod tests;
