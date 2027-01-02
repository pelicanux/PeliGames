//! Account services shared by native hosts. Credentials never enter UI summaries.
pub mod credential_storage;
pub mod discord_account;
pub mod matrix_account;
mod vault;
pub type Browser = std::sync::Arc<dyn Fn(String) -> Result<(), String> + Send + Sync>;

pub fn credential_application() -> &'static str {
    crate::paths::APP_IDENTIFIER
}

pub mod benefits;

pub mod discord_widget;
