//! Matrix media upload and MXC download helpers (attachments & avatars).
use super::models::*;
use crate::connections::matrix_account::{checked, client, get, session, API};
use serde_json::{json, Value};

pub async fn upload_file_message(
    room: &str,
    filename: &str,
    mime: &str,
    bytes: Vec<u8>,
    room_encrypted: bool,
) -> Result<String, String> {
    ensure_unencrypted_check(room_encrypted)?;
    if bytes.is_empty() || bytes.len() > 25 * 1024 * 1024 {
        return Err("Envie um arquivo de até 25 MB.".into());
    }
    let data = session().await?;
    let http = client()?;
    let safe_name = filename.trim();
    let clean_name = if safe_name.is_empty() {
        "arquivo"
    } else {
        safe_name
    };
    let upload_url = format!(
        "{API}/_matrix/media/v3/upload?filename={}",
        urlencoding::encode(clean_name)
    );
    let mime_header = if mime.trim().is_empty() {
        "application/octet-stream"
    } else {
        mime.trim()
    };
    let size = bytes.len();
    let up_res = checked(
        http.post(upload_url)
            .bearer_auth(&data.access_token)
            .header("Content-Type", mime_header)
            .body(bytes)
            .send()
            .await
            .map_err(|_| "Não foi possível enviar o arquivo.".to_string())?,
    )
    .await?;
    if !up_res.status().is_success() {
        return Err(format!(
            "O servidor recusou o arquivo (HTTP {}).",
            up_res.status().as_u16()
        ));
    }
    let up_val: Value = up_res
        .json()
        .await
        .map_err(|_| "Upload inválido.".to_string())?;
    let mxc = up_val["content_uri"]
        .as_str()
        .ok_or("URL do arquivo ausente.")?;
    let msgtype = if mime_header.starts_with("image/") {
        "m.image"
    } else if mime_header.starts_with("video/") {
        "m.video"
    } else {
        "m.file"
    };
    let txn = uuid::Uuid::new_v4().simple().to_string();
    let url = format!(
        "{API}/_matrix/client/v3/rooms/{}/send/m.room.message/{txn}",
        room_path(room)?
    );
    let content = json!({
        "msgtype": msgtype,
        "body": clean_name,
        "url": mxc,
        "info": { "mimetype": mime_header, "size": size }
    });
    let res = checked(
        http.put(url)
            .bearer_auth(&data.access_token)
            .json(&content)
            .send()
            .await
            .map_err(|_| "Não foi possível publicar o arquivo.".to_string())?,
    )
    .await?;
    if !res.status().is_success() {
        return Err("O Matrix recusou publicar o arquivo.".into());
    }
    let val: Value = res.json().await.unwrap_or(Value::Null);
    Ok(val["event_id"].as_str().unwrap_or("").to_string())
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
