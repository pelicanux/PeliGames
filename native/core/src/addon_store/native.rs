//! Verified native add-on boundary. Package selection and managed storage are host-owned.
use super::*;
use peligames_addon_kit::{
    manifest::{Capability, Target},
    native_ui::{COVERS_METHOD, Descriptor, Session},
    registry,
};
use serde_json::Value;
impl Manager {
    pub async fn native_session(
        &self,
        id: &str,
        target: Target,
        route: &str,
    ) -> Result<Session, String> {
        let _lock = self.gate.lock().await;
        self.read_native_session(id, target, route)
    }

    pub async fn native_launch_session(
        &self,
        id: &str,
        route: &str,
        minimum_version: &semver::Version,
    ) -> Result<Option<Session>, String> {
        let _lock = self.gate.lock().await;
        let state = self.store().read()?;
        let Some(addon) = state.addons.get(id).filter(|addon| addon.enabled) else {
            return Ok(None);
        };
        let Some(version) = addon.selected.as_ref().and_then(|id| addon.versions.get(id)) else {
            return Err("Seleção do add-on de mods indisponível.".into());
        };
        let selected = semver::Version::parse(&version.manifest.version).map_err(|e| e.to_string())?;
        if &selected < minimum_version
            || !version.manifest.capabilities.contains(&Capability::LaunchProfiles)
        {
            return Ok(None);
        }
        self.read_native_session(id, Target::GameMods, route).map(Some)
    }

    fn read_native_session(&self, id: &str, target: Target, route: &str) -> Result<Session, String> {
        // This reads the descriptor only. Service startup checks the full payload.
        let bundle = ui::load_native_descriptor(
            &self.store(),
            id,
            target.clone(),
            route,
            &self.host,
            &self.platform,
        )?;
        let descriptor: Descriptor = serde_json::from_str(&bundle.source).map_err(|_| {
            "This package has no native GPUI entrypoint; install its native version".to_string()
        })?;
        if descriptor.schema_version != 1 {
            return Err("Unsupported native UI schema".into());
        }
        Ok(Session {
            id: id.into(),
            target,
            route: route.into(),
            selection: bundle.selection,
        })
    }
    pub async fn native_call(
        &self,
        session: &Session,
        method: &str,
        request: Value,
    ) -> Result<Value, String> {
        if !["native.view", "native.action", "job.inspect", COVERS_METHOD].contains(&method) {
            return Err("Unsupported native UI method".into());
        }
        let pending = {
            let _lock = self.gate.lock().await;
            let store = self.store();
            let state = store.read()?;
            if !registry::selection_current(&state, &session.selection) {
                return Err("Add-on selection changed; reopen its controls".into());
            }
            let selected =
                registry::resolve_selection(&state, &session.id, &self.host, &self.platform)?;
            let manifest = selected.get(&session.id).ok_or("Missing native add-on")?;
            if method == "native.action" {
                if let Some(path) = request
                    .pointer("/context/directory")
                    .and_then(Value::as_str)
                {
                    if !manifest.capabilities.contains(&Capability::GameFiles) {
                        return Err("Game file access not declared".into());
                    }
                    let path = Path::new(path);
                    if !path.is_absolute() || !path.is_dir() {
                        return Err("Invalid game directory".into());
                    }
                    ensure_writable(&self.root, path)?;
                }
            }
            let storage = manifest
                .component_directory
                .clone()
                .unwrap_or_else(|| format!("{}/{id}", layout::ADDON_COMPONENTS, id = session.id));
            self.services.submit(store,&state,&session.id,method,serde_json::json!({"host":{"component_directory":layout::join(&self.root,&storage)},"request":request}),&self.host,&self.platform).map_err(|e|e.to_string())?
        };
        pending.wait().await.map_err(|e| e.to_string())
    }
}

fn ensure_writable(root: &Path, path: &Path) -> Result<(), String> {
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    let index = layout::join(root, "library/installed-destinations.json");
    for directory in crate::installation_records::destinations(&index)? {
        let metadata = Path::new(&directory).join("copy.json");
        if !metadata.is_file() {
            continue;
        }
        let bytes = package::bounded_read(&metadata, 1024 * 1024)?;
        let copy: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if copy["kind"] == "overlay" {
            let source = Path::new(copy["source"].as_str().ok_or("Invalid overlay base")?);
            let base = source.canonicalize().unwrap_or_else(|_| source.into());
            if path.starts_with(base) {
                return Err(
                    "Esta pasta pertence a uma base reservada. Use a cópia overlay.".into(),
                );
            }
        }
    }
    Ok(())
}
