//! Transitional host adapter: re-exports shared store artwork lookups from `peligames_core`.
pub(super) use peligames_core::store_artwork::{
    catalog_title, fetch_cover, fetch_steam_assets, fetch_steam_banners, fetch_steam_cover,
};
