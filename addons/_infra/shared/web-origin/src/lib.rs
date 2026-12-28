//! Downloads of the add-ons over the network, as an origin of the kit.
use peligames_addon_kit::managed::{Answer, Arrived, File, Origin};
use std::{error::Error, time::Duration};

/// The reason of a file refused for its size.
pub const TOO_LARGE: &str = "The download exceeds the size limit";
/// Where GitLab says the SHA-256 of a package.
const CHECKSUM: &str = "x-checksum-sha256";

pub struct Web;

impl Origin for Web {
    fn get(&self, url: &str, limit: u64, arrived: Arrived) -> Answer {
        let url = url.to_owned();
        Box::pin(async move {
            let file = get(&url, limit, arrived).await;
            file.map_err(|error| error.to_string())
        })
    }
}

async fn get(
    url: &str,
    limit: u64,
    arrived: Arrived,
) -> Result<File, Box<dyn Error + Send + Sync>> {
    let mut response = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        // A slow connection may take as long as it needs; one that stopped may not.
        .read_timeout(Duration::from_secs(60))
        .user_agent("PeliGames-addon")
        .build()?
        .get(url)
        .send()
        .await?
        .error_for_status()?;
    let total = response.content_length().filter(|size| *size > 0);
    if total.is_some_and(|size| size > limit) {
        return Err(TOO_LARGE.into());
    }
    let sha256 = response.headers().get(CHECKSUM);
    let sha256 = sha256.map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned());
    let mut content = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if (content.len() + chunk.len()) as u64 > limit {
            return Err(TOO_LARGE.into());
        }
        content.extend_from_slice(&chunk);
        arrived(content.len() as u64, total);
    }
    Ok(File { content, sha256 })
}
