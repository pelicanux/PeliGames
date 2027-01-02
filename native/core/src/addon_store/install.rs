//! One dependency preparation/registration transaction for both desktop hosts.
use super::{Progress, download};
use peligames_addon_kit::{
    catalog::Catalog,
    package,
    registry::{State, Store},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

/// Set by whoever gives up on an installation.
pub type Cancel = Arc<AtomicBool>;
/// The error of an installation that was given up.
pub const CANCELLED: &str = "cancelled";

/// Ends when `cancel` is set.
async fn requested(cancel: &AtomicBool) {
    while !cancel.load(Ordering::Relaxed) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

pub async fn install(
    store: Store,
    catalog: Catalog,
    ids: Vec<String>,
    host: String,
    platform: String,
    progress: Arc<dyn Fn(Progress) + Send + Sync>,
    cancel: Cancel,
) -> Result<State, String> {
    let plan = catalog.plan(&ids, &host, &platform)?;
    let recovery = store.clone();
    tokio::task::spawn_blocking(move || recovery.recover())
        .await
        .map_err(|e| e.to_string())??;
    let mut receipts = Vec::new();
    for entry in plan {
        let root = store.packages.clone();
        let cached_entry = entry.clone();
        let target = platform.clone();
        if let Some(receipt) =
            tokio::task::spawn_blocking(move || package::cached(&root, &cached_entry, &target))
                .await
                .map_err(|e| e.to_string())??
        {
            receipts.push(receipt);
            continue;
        }
        let artifact = &entry.artifacts[&platform];
        progress(Progress {
            id: entry.manifest.id.clone(),
            phase: "connecting",
            downloaded: 0,
            total: artifact.bytes,
        });
        let bytes = tokio::select! {
            biased;
            () = requested(&cancel) => return Err(CANCELLED.into()),
            bytes = download(artifact, &entry.manifest.id, progress.as_ref()) => bytes?,
        };
        progress(Progress {
            id: entry.manifest.id.clone(),
            phase: "verifying",
            downloaded: bytes.len() as u64,
            total: artifact.bytes,
        });
        let root = store.packages.clone();
        let entry = entry.clone();
        let target = platform.clone();
        receipts.push(
            tokio::task::spawn_blocking(move || package::prepare(&root, &entry, &target, &bytes))
                .await
                .map_err(|e| e.to_string())??,
        );
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(CANCELLED.into());
    }
    // No selection is enabled until every dependency is prepared and verified.
    tokio::task::spawn_blocking(move || store.register(&receipts, &host, &platform))
        .await
        .map_err(|e| e.to_string())?
}
