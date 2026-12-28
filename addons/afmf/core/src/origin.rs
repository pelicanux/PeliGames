//! The official releases, over the network.
use peligames_addon_kit::managed::{Answer, Arrived, File, Origin};
use std::time::Duration;

pub struct GitHub;

impl Origin for GitHub {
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
        .user_agent("PeliGames-AFMF")
        .build()?
        .get(url)
        .send()
        .await?
        .error_for_status()?;
    let total = response.content_length().filter(|size| *size > 0);
    if total.is_some_and(|size| size > limit) {
        return Err("AFMF download exceeds limit".into());
    }
    let mut content = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if (content.len() + chunk.len()) as u64 > limit {
            return Err("AFMF download exceeds limit".into());
        }
        content.extend_from_slice(&chunk);
        arrived(content.len() as u64, total);
    }
    Ok(File {
        content,
        sha256: None,
    })
}
