//! Account operations run on the shared async runtime; browser opening is delegated to the host.
use crate::{DesktopServices, proton::runtime};
pub use core::{
    Browser,
    discord_account::{Account as DiscordAccount, Status as DiscordStatus},
};
use peligames_core::connections::{self as core, credential_storage as storage};
pub use peligames_core::discord_presence::{
    Preferences as PresencePreferences, Presence, Status as PresenceStatus,
};
use serde::{Deserialize, Serialize};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
pub use storage::StorageStatus;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    Discord,
    Matrix,
}
impl Service {
    pub const ALL: [Self; 2] = [Self::Discord, Self::Matrix];
    pub fn id(self) -> &'static str {
        match self {
            Self::Discord => "discord",
            Self::Matrix => "matrix",
        }
    }
    pub fn index(self) -> usize {
        match self {
            Self::Discord => 0,
            Self::Matrix => 1,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub matrix_sharing: bool,
    pub matrix_covers: bool,
    pub sound_enabled: bool,
    pub sound_volume: u8,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            matrix_sharing: false,
            matrix_covers: true,
            sound_enabled: true,
            sound_volume: 35,
        }
    }
}
pub enum AccountStatus {
    Discord(DiscordStatus),
    Matrix {
        user: Option<String>,
        pending: bool,
        error: Option<String>,
    },
}
pub enum Action {
    Refresh,
    Connect,
    Disconnect,
    Cancel,
    Storage(bool),
}
pub struct Summary {
    pub status: AccountStatus,
    pub storage: StorageStatus,
}
impl DesktopServices {
    pub fn cached_discord_connection(&self) -> Result<Summary, String> {
        runtime()?.block_on(async {
            let status =
                AccountStatus::Discord(core::discord_account::cached_discord_account().await?);
            Ok(Summary {
                status,
                storage: storage::connection_storage_status(Service::Discord.id().into()).await?,
            })
        })
    }
    pub fn connection(&self, service: Service) -> Result<Summary, String> {
        runtime()?.block_on(async {
            let status = match service {
                Service::Discord => {
                    AccountStatus::Discord(core::discord_account::load_discord_account().await?)
                }
                Service::Matrix => {
                    let s = core::matrix_account::matrix_chat_status().await?;
                    AccountStatus::Matrix {
                        user: s["user_id"].as_str().map(str::to_string),
                        pending: s["pending"].as_bool().unwrap_or(false),
                        error: s["error"].as_str().map(str::to_string),
                    }
                }
            };
            Ok(Summary {
                status,
                storage: storage::connection_storage_status(service.id().into()).await?,
            })
        })
    }
    pub fn connection_action(
        &self,
        service: Service,
        action: Action,
        _language: String,
        browser: Browser,
    ) -> Result<(), String> {
        runtime()?.block_on(async {
            match action {
                Action::Refresh => {}
                Action::Storage(temporary) => {
                    storage::set_connection_temporary(service.id().into(), temporary).await?;
                }
                Action::Connect => match service {
                    Service::Discord => {
                        core::discord_account::connect_discord_account(browser).await?
                    }
                    Service::Matrix => core::matrix_account::connect_matrix_chat(browser).await?,
                },
                Action::Disconnect | Action::Cancel => match service {
                    Service::Discord => core::discord_account::disconnect_discord_account().await?,
                    Service::Matrix => {
                        core::matrix_account::disconnect_matrix_chat().await?;
                        self.forget_matrix_avatars();
                    }
                },
            }
            Ok(())
        })
    }
    /// Plays the notification chime. Chimes keep a minimum interval between them,
    /// except when the person is testing the sound.
    pub fn notification_sound(&self, volume: u8, test: bool) -> Result<bool, String> {
        static LAST_PLAYED: Mutex<Option<Instant>> = Mutex::new(None);
        if volume == 0 {
            return Ok(false);
        }
        {
            let mut last = LAST_PLAYED.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            if !chime_allowed(*last, now, test) {
                return Ok(false);
            }
            *last = Some(now);
        }
        peligames_core::notification_sound::play_notification_sound(volume as u32)
    }
    pub fn create_presence(&self) -> Result<peligames_core::discord_presence::Presence, String> {
        let runtime = peligames_core::discord_socket::runtime_dir();
        let mut endpoints = peligames_core::discord_socket::candidates(&runtime);
        let temp = std::env::temp_dir();
        if temp != runtime {
            endpoints.extend(peligames_core::discord_socket::candidates(&temp));
        }
        peligames_core::discord_presence::Presence::new(
            peligames_core::paths::layout::join(self.root(), "discord-presence.json"),
            endpoints,
            std::sync::Arc::new(|_| {}),
        )
    }
}
const CHIME_INTERVAL: Duration = Duration::from_millis(1500);

fn chime_allowed(last: Option<Instant>, now: Instant, test: bool) -> bool {
    test || last.is_none_or(|last| now.duration_since(last) >= CHIME_INTERVAL)
}

pub fn verified_benefit(status: &DiscordStatus) -> Option<core::benefits::Claims> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis() as u64;
    core::benefits::verify(status, now)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chimes_keep_an_interval_except_when_testing() {
        let first = Instant::now();
        let soon = first + Duration::from_millis(1499);
        assert!(chime_allowed(None, first, false));
        assert!(!chime_allowed(Some(first), soon, false));
        assert!(chime_allowed(Some(first), soon, true));
        assert!(chime_allowed(Some(first), first + CHIME_INTERVAL, false));
    }
    #[test]
    fn temporary_account_summary_and_modes_never_require_keyring_or_plaintext_files() {
        let root =
            std::env::temp_dir().join(format!("peligames-account-fixture-{}", std::process::id()));
        let host = DesktopServices::open(root.clone()).unwrap();
        for service in Service::ALL {
            runtime()
                .unwrap()
                .block_on(storage::set_connection_temporary(service.id().into(), true))
                .unwrap();
            let summary = host.connection(service).unwrap();
            assert!(summary.storage.temporary);
            assert!(!summary.storage.in_use);
            match summary.status {
                AccountStatus::Discord(s) => assert!(s.account.is_none()),
                AccountStatus::Matrix { user, .. } => assert!(user.is_none()),
            }
        }
        assert!(std::fs::read_dir(&root).unwrap().next().is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
}

/// Same local date shown by DiscordConnection's toLocaleDateString.
pub fn verification_date(milliseconds: u64, language: &str) -> String {
    let timestamp = (milliseconds / 1000) as libc::time_t;
    let mut date: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&timestamp, &mut date) }.is_null() {
        return String::new();
    }
    if language == "pt-BR" {
        format!(
            "{:02}/{:02}/{}",
            date.tm_mday,
            date.tm_mon + 1,
            date.tm_year + 1900
        )
    } else {
        format!(
            "{}/{}/{}",
            date.tm_mon + 1,
            date.tm_mday,
            date.tm_year + 1900
        )
    }
}

pub use peligames_core::connections::discord_widget::Widget as DiscordWidget;
impl crate::DesktopServices {
    pub fn discord_community_widget(&self) -> Result<DiscordWidget, String> {
        crate::proton::runtime()?.block_on(peligames_core::connections::discord_widget::fetch())
    }
}

impl crate::DesktopServices {
    pub fn discord_community_avatars(
        &self,
        widget: &DiscordWidget,
    ) -> Result<std::collections::BTreeMap<String, image::RgbaImage>, String> {
        let images = crate::proton::runtime()?
            .block_on(peligames_core::connections::discord_widget::avatars(widget));
        Ok(images
            .into_iter()
            .filter_map(|(id, bytes)| {
                let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
                    .with_guessed_format()
                    .ok()?;
                let mut limits = image::Limits::default();
                limits.max_image_width = Some(512);
                limits.max_image_height = Some(512);
                reader.limits(limits);
                let mut image = reader.decode().ok()?.into_rgba8();
                for pixel in image.pixels_mut() {
                    pixel.0.swap(0, 2);
                }
                Some((id, image))
            })
            .collect())
    }
}
