//! Installs example packages the way a local import does, for the tests of every launch route.
use super::store;
use crate::{
    addon_store::ADDON_HOST_VERSION as HOST,
    game_overlay::LAUNCHER_FOLDER,
    paths::{self, layout},
};
use peligames_addon_kit::{
    manifest::{Capability, Category, Manifest},
    package,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{MutexGuard, PoisonError},
};

fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

pub(crate) fn install(root: &Path, id: &str, category: Option<Category>, launches: bool) {
    let mut manifest: Manifest = serde_json::from_str(include_str!(
        "../../../../addons/_infra/template/manifest.json"
    ))
    .unwrap();
    manifest.id = id.into();
    manifest.name = format!("{id} name");
    manifest.category = category;
    manifest.platforms = vec![platform()];
    manifest.contributions.clear();
    manifest.entrypoints.ui = None;
    if launches {
        manifest.capabilities.push(Capability::NativeLaunch);
    }
    let payload = std::env::temp_dir().join(format!("peligames-payload-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(payload.join("bin")).unwrap();
    fs::write(payload.join("LICENSE"), "GPL-3.0-only fixture").unwrap();
    fs::write(payload.join("bin/example-service"), "#!/bin/sh\n").unwrap();
    let bytes = package::pack(manifest, &payload).unwrap();
    fs::remove_dir_all(payload).unwrap();
    let store = store(root);
    let digest = package::digest(&bytes);
    let receipt =
        package::prepare_local(&store.packages, &bytes, &digest, HOST, &platform()).unwrap();
    store.register(&[receipt], HOST, &platform()).unwrap();
    enable(root, id, true);
}

pub(crate) fn enable(root: &Path, id: &str, enabled: bool) {
    store(root).enable(id, enabled, HOST, &platform()).unwrap();
}

/// The launcher folder that the whole test process shares, for one test at a time. What the test
/// installed leaves with it, even when it fails.
pub(crate) struct SharedLauncher {
    pub root: PathBuf,
    _folder: MutexGuard<'static, ()>,
}
impl SharedLauncher {
    pub fn lock() -> Self {
        let folder = LAUNCHER_FOLDER.lock().unwrap_or_else(PoisonError::into_inner);
        Self { root: paths::app_root().unwrap(), _folder: folder }
    }
}
impl Drop for SharedLauncher {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(layout::join(&self.root, layout::ADDON_PACKAGES));
        let _ = fs::remove_file(layout::join(&self.root, layout::ADDON_STATE));
        let _ = fs::remove_dir_all(self.root.join("components/FrameGeneration"));
    }
}

/// Writes what a version that still used wrapper scripts left behind, and returns the script.
pub(crate) fn old_script(root: &Path, id: &str) -> String {
    let script = root.join("components/FrameGeneration/profiles/old-game.sh");
    fs::create_dir_all(script.parent().unwrap()).unwrap();
    let saved = serde_json::json!({"backend": id, "enabled": true, "overlay_enabled": true});
    fs::write(script.with_extension("json"), saved.to_string()).unwrap();
    script.to_string_lossy().into_owned()
}
