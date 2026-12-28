//! The official releases, over the network.
use crate::Failure;
use peligames_addon_kit::managed::{Answer, Arrived, File, Origin};
use std::{sync::Arc, time::Duration};

pub struct GitHub;

impl Origin for GitHub {
    fn get(&self, url: &str, limit: u64, arrived: Arrived) -> Answer {
        let url = url.to_owned();
        Box::pin(async move { get(&url, limit, arrived).await })
    }
}

/// The reason is always one that the interface explains.
pub(crate) async fn receive(
    origin: &dyn Origin,
    url: &str,
    limit: u64,
    arrived: impl Fn(u64, Option<u64>) + Send + Sync + 'static,
) -> Result<Vec<u8>, Failure> {
    let answer = origin.get(url, limit, Arc::new(arrived)).await;
    let file = answer.map_err(|e| Failure::parse(&e).unwrap_or(Failure::Network))?;
    Ok(file.content)
}

async fn get(url: &str, limit: u64, arrived: Arrived) -> Result<File, String> {
    let mut response = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(120))
        .user_agent("PeliGames-frame-generation")
        .build()
        .map_err(|e| e.to_string())?
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|_| Failure::Network)?;
    let total = response.content_length().filter(|size| *size > 0);
    if total.is_some_and(|size| size > limit) {
        return Err(Failure::Package.into());
    }
    let mut content = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| Failure::Network)? {
        if (content.len() + chunk.len()) as u64 > limit {
            return Err(Failure::Package.into());
        }
        content.extend_from_slice(&chunk);
        arrived(content.len() as u64, total);
    }
    Ok(File {
        content,
        sha256: None,
    })
}
