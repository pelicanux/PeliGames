//! Downloading and installing the recorder that this add-on uses.
use peligames_addon_kit::{
    jobs::Report,
    managed::{Answer, Arrived, File, Origin},
    protocol::TransferProgress,
};
use peligames_gpu_screen_recorder::capture_runtime::{self, Progress};
use std::{sync::Arc, time::Duration};

const PACKAGE_LIMIT: u64 = 80 * 1024 * 1024;

type Install = fn(&[u8], &dyn Fn(Progress), &dyn Fn() -> bool) -> Result<(), String>;

/// Where the package comes from and what is done with it. The tests replace both.
#[derive(Clone)]
pub(crate) struct Source {
    pub(crate) origin: Arc<dyn Origin>,
    pub(crate) install: Install,
}

impl Default for Source {
    fn default() -> Self {
        Self {
            origin: Arc::new(Web),
            install: |package, progress, active| {
                capture_runtime::install_bytes(package, progress, active).map(|_| ())
            },
        }
    }
}

impl Source {
    pub(crate) async fn fetch(&self, report: Report) -> Result<Vec<u8>, String> {
        let arrived = Arc::new(move |downloaded, total| {
            report(TransferProgress {
                phase: "downloading",
                downloaded,
                total,
            })
        });
        let url = capture_runtime::URL;
        let file = self.origin.get(url, PACKAGE_LIMIT, arrived).await?;
        Ok(file.content)
    }

    /// Verifies, unpacks and puts the package in use. Without success, what was there stays.
    pub(crate) async fn keep(
        self,
        package: Vec<u8>,
        report: Report,
        active: impl Fn() -> bool + Send + 'static,
    ) -> Result<(), String> {
        let work = move || {
            let progress = |step: Progress| {
                report(TransferProgress {
                    phase: step.phase,
                    downloaded: step.downloaded,
                    total: step.total,
                })
            };
            (self.install)(&package, &progress, &active)
        };
        tokio::task::spawn_blocking(work)
            .await
            .map_err(|e| e.to_string())?
    }
}

struct Web;

impl Origin for Web {
    fn get(&self, url: &str, limit: u64, arrived: Arrived) -> Answer {
        let url = url.to_owned();
        Box::pin(async move {
            get(&url, limit, arrived)
                .await
                .map_err(|error| error.to_string())
        })
    }
}

async fn get(
    url: &str,
    limit: u64,
    arrived: Arrived,
) -> Result<File, Box<dyn std::error::Error + Send + Sync>> {
    let mut response = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(180))
        .build()?
        .get(url)
        .send()
        .await?
        .error_for_status()?;
    let total = response.content_length().filter(|size| *size > 0);
    if total.is_some_and(|size| size > limit) {
        return Err("Recorder package too large".into());
    }
    let mut content = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if (content.len() + chunk.len()) as u64 > limit {
            return Err("Recorder package too large".into());
        }
        content.extend_from_slice(&chunk);
        arrived(content.len() as u64, total);
    }
    Ok(File {
        content,
        sha256: None,
    })
}
