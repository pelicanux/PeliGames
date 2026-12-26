//! Public community widget data; no account token or bot is used.
use serde::Deserialize;
#[derive(Clone, Deserialize)]
pub struct Widget {
    pub name: String,
    #[serde(default)]
    pub presence_count: u32,
    #[serde(default)]
    pub members: Vec<Member>,
}
#[derive(Clone, Deserialize)]
pub struct Member {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub game: Option<Activity>,
}
#[derive(Clone, Deserialize)]
pub struct Activity {
    pub name: String,
}
pub async fn fetch() -> Result<Widget, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .get("https://discord.com/api/guilds/1088170837921779812/widget.json")
        .send()
        .await
        .map_err(|e| format!("Não foi possível carregar o painel Discord: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Painel Discord indisponível: {e}"))?;
    if response.content_length().is_some_and(|n| n > 1024 * 1024) {
        return Err("Painel Discord excedeu o limite de dados.".into());
    }
    let data = response.bytes().await.map_err(|e| e.to_string())?;
    if data.len() > 1024 * 1024 {
        return Err("Painel Discord excedeu o limite de dados.".into());
    }
    serde_json::from_slice(&data).map_err(|e| format!("Resposta do painel Discord inválida: {e}"))
}

pub async fn avatars(widget: &Widget) -> Vec<(String, Vec<u8>)> {
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .build()
    else {
        return Vec::new();
    };
    let mut result = Vec::new();
    for batch in widget.members.chunks(8) {
        let mut tasks = tokio::task::JoinSet::new();
        for member in batch {
            let Some(url) = member
                .avatar_url
                .as_deref()
                .and_then(|url| reqwest::Url::parse(url).ok())
                .filter(|url| {
                    url.scheme() == "https"
                        && matches!(
                            url.host_str(),
                            Some("cdn.discordapp.com" | "media.discordapp.net")
                        )
                })
            else {
                continue;
            };
            let client = client.clone();
            let id = member.id.clone();
            tasks.spawn(async move {
                let response = client.get(url).send().await.ok()?.error_for_status().ok()?;
                if response.content_length().is_some_and(|n| n > 256 * 1024) {
                    return None;
                }
                let data = response.bytes().await.ok()?;
                (data.len() <= 256 * 1024).then(|| (id, data.to_vec()))
            });
        }
        while let Some(Ok(image)) = tasks.join_next().await {
            if let Some(image) = image {
                result.push(image);
            }
        }
    }
    result
}
