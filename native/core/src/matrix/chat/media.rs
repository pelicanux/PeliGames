//! Matrix media upload and MXC download helpers (attachments & avatars).
use super::{models::*, posts::Transfer};
use crate::connections::matrix_account::{checked, client, get, session, API};
use serde_json::{json, Value};
use std::time::Duration;

/// Keeps a file on the server, for a message to point to.
async fn upload(filename: &str, mime: &str, bytes: Vec<u8>) -> Result<String, String> {
    if bytes.is_empty() || bytes.len() > 25 * 1024 * 1024 {
        return Err("Envie um arquivo de até 25 MB.".into());
    }
    let data = session().await?;
    let response = checked(
        client()?
            .post(upload_url(filename))
            .bearer_auth(&data.access_token)
            .header("Content-Type", mime)
            .body(bytes)
            .send()
            .await
            .map_err(|_| "Não foi possível enviar o arquivo.".to_string())?,
    )
    .await?;
    uploaded(response).await
}

pub(super) fn upload_url(filename: &str) -> String {
    format!("{API}/_matrix/media/v3/upload?filename={}", urlencoding::encode(filename))
}

/// Where the server says that it kept the file.
pub(super) async fn uploaded(response: reqwest::Response) -> Result<String, String> {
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
pub(super) async fn publish(room: &str, content: &Value) -> Result<String, String> {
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

pub async fn fetch_media(
    mxc: &str,
    thumbnail: Option<(u32, u32)>,
    max_bytes: usize,
) -> Result<Option<(String, Vec<u8>)>, String> {
    receive(mxc, thumbnail, max_bytes, None).await
}

/// `transfer` is told what already came, and says how long it may take.
pub(super) async fn receive(
    mxc: &str,
    thumbnail: Option<(u32, u32)>,
    max_bytes: usize,
    transfer: Option<(&Transfer, Duration)>,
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
    let mut request = http.get(url).bearer_auth(&data.access_token);
    if let Some((_, longest)) = transfer {
        request = request.timeout(longest);
    }
    let mut response = request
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
    if let Some((transfer, _)) = transfer {
        transfer.begin(response.content_length().unwrap_or(0));
    }
    let mut out = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Falha ao baixar mídia.".to_string())?
    {
        if out.len() + chunk.len() > max_bytes {
            return Ok(None);
        }
        if let Some((transfer, _)) = transfer {
            transfer.advance(chunk.len());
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
