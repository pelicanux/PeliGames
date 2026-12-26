//! Legacy Tauri adapter; package/catalog logic lives in the shared native core.
use crate::core::paths::{app_path, layout};
use peligames_addon_kit::catalog::Catalog;
pub(super) fn load() -> Result<(Catalog, bool), String> {
    peligames_core::addon_store::catalog::load_at(&app_path(layout::ADDON_CATALOG)?)
}
pub(super) fn publish(bytes: &[u8]) -> Result<(), String> {
    peligames_core::addon_store::catalog::publish_at(&app_path(layout::ADDON_CATALOG)?, bytes)
}
pub(super) use peligames_core::addon_store::catalog::fetch;
