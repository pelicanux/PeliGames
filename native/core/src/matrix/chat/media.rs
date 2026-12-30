//! Matrix media upload and MXC download helpers (attachments & avatars).
use super::models::*;
use crate::connections::matrix_account::{checked, client, get, session, API};
use serde_json::{json, Value};

/// Keeps a file on the server, for a message to point to.
async fn upload(filename: &str, mime: &str, bytes: Vec<u8>) -> Result<String, String> {
    if bytes.is_empty() || bytes.len() > 25 * 1024 * 1024 {
        return Err("Envie um arquivo de até 25 MB.".into());
    }
    let data = session().await?;
    let url =
        format!("{API}/_matrix/media/v3/upload?filename={}", urlencoding::encode(filename));
    let response = checked(
        client()?
            .post(url)
            .bearer_auth(&data.access_token)
            .header("Content-Type", mime)
            .body(bytes)
            .send()
            .await
            .map_err(|_| "Não foi possível enviar o arquivo.".to_string())?,
    )
    .await?;
    if !response.status().is_success() {
        return Err(format!(
            "O servidor recusou o arquivo (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let value: Value =
        response.json().await.map_err(|_| "Upload inválido.".to_string())?;
    value["content_uri"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "URL do arquivo ausente.".into())
}

/// Sends the message that shows an uploaded file.
async fn publish(room: &str, content: &Value) -> Result<String, String> {
    let data = session().await?;
    let txn = uuid::Uuid::new_v4().simple().to_string();
    let url = format!(
        "{API}/_matrix/client/v3/rooms/{}/send/m.room.message/{txn}",
        room_path(room)?
    );
    let response = checked(
        client()?
            .put(url)
            .bearer_auth(&data.access_token)
            .json(content)
            .send()
            .await
            .map_err(|_| "Não foi possível publicar o arquivo.".to_string())?,
    )
    .await?;
    if !response.status().is_success() {
        return Err("O Matrix recusou publicar o arquivo.".into());
    }
    let value: Value = response.json().await.unwrap_or(Value::Null);
    Ok(value["event_id"].as_str().unwrap_or("").to_string())
}

pub async fn upload_file_message(
    room: &str,
    filename: &str,
    mime: &str,
    bytes: Vec<u8>,
    room_encrypted: bool,
) -> Result<String, String> {
    ensure_unencrypted_check(room_encrypted)?;
    let name = Some(filename.trim()).filter(|name| !name.is_empty()).unwrap_or("arquivo");
    let mime =
        Some(mime.trim()).filter(|mime| !mime.is_empty()).unwrap_or("application/octet-stream");
    let size = bytes.len();
    let mxc = upload(name, mime, bytes).await?;
    let msgtype = if mime.starts_with("image/") {
        "m.image"
    } else if mime.starts_with("video/") {
        "m.video"
    } else {
        "m.file"
    };
    let content = json!({
        "msgtype": msgtype,
        "body": name,
        "url": mxc,
        "info": { "mimetype": mime, "size": size }
    });
    publish(room, &content).await
}

/// A JPEG picture, ready to be posted.
pub struct Picture {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

const PICTURE_NAME: &str = "gameplay.jpg";

/// Posts a picture in the gallery of the community. The name of the file of the person is not
/// sent.
pub async fn post_picture(
    room: &str,
    picture: Picture,
    caption: &str,
    game: Option<&str>,
) -> Result<String, String> {
    let size = picture.bytes.len();
    let mxc = upload(PICTURE_NAME, "image/jpeg", picture.bytes).await?;
    let info = json!({
        "mimetype": "image/jpeg", "size": size, "w": picture.width, "h": picture.height
    });
    publish(room, &picture_content(&mxc, info, caption, game)).await
}

fn picture_content(mxc: &str, info: Value, caption: &str, game: Option<&str>) -> Value {
    let caption: String = caption.trim().chars().take(500).collect();
    // Other clients show the body as the caption when it is not the name of the file.
    let body = if caption.is_empty() { PICTURE_NAME } else { &caption };
    let mut content = json!({
        "msgtype": "m.image", "body": body, "filename": PICTURE_NAME, "url": mxc, "info": info
    });
    if let Some(game) = game.and_then(clean_activity) {
        content[GAME_KEY] = json!(game);
    }
    content
}

pub async fn fetch_media(
    mxc: &str,
    thumbnail: Option<(u32, u32)>,
    max_bytes: usize,
) -> Result<Option<(String, Vec<u8>)>, String> {
    let Some((server, media_id)) = mxc_parts(mxc) else {
        return Ok(None);
    };
    let data = session().await?;
    let http = client()?;
    let url = match thumbnail {
        Some((w, h)) => format!(
            "{API}/_matrix/client/v1/media/thumbnail/{server}/{media_id}?width={w}&height={h}&method=scale"
        ),
        None => format!("{API}/_matrix/client/v1/media/download/{server}/{media_id}"),
    };
    let mut response = http
        .get(url)
        .bearer_auth(&data.access_token)
        .send()
        .await
        .map_err(|_| "Mídia indisponível.".to_string())?;
    if !response.status().is_success() {
        return Ok(None);
    }
    let mime = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .split(';')
        .next()
        .unwrap_or("application/octet-stream")
        .to_string();
    let mut out = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Falha ao baixar mídia.".to_string())?
    {
        if out.len() + chunk.len() > max_bytes {
            return Ok(None);
        }
        out.extend_from_slice(&chunk);
    }
    Ok(Some((mime, out)))
}

pub async fn fetch_user_avatar(user: &str) -> Result<Option<(String, Vec<u8>)>, String> {
    if !user_valid(user) {
        return Ok(None);
    }
    let data = session().await?;
    let profile = get(
        &format!("/_matrix/client/v3/profile/{}", urlencoding::encode(user)),
        &data.access_token,
    )
    .await?;
    let Some(mxc) = profile.and_then(|v| v["avatar_url"].as_str().map(str::to_string)) else {
        return Ok(None);
    };
    fetch_media(&mxc, Some((96, 96)), 1024 * 1024).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_posted_picture_is_read_with_its_caption_and_its_game() {
        let read = |caption: &str, game| {
            let content = picture_content("mxc://x/a", json!({}), caption, game);
            let event = json!({
                "type": "m.room.message", "event_id": "$a", "sender": "@ana:x", "content": content
            });
            match chat_event(&event) {
                Some(TimelineItem::Message(message)) => message,
                other => panic!("{other:?}"),
            }
        };
        let message = read(" Zerei! ", Some("Hades"));
        assert_eq!((message.caption(), message.game.as_deref()), (Some("Zerei!"), Some("Hades")));
        assert_eq!(message.url.as_deref(), Some("mxc://x/a"));
        let message = read("", None);
        assert_eq!((message.caption(), message.game.as_deref()), (None, None));
    }
}
