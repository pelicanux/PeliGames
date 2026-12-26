//! Matrix user profile, blocklist (`m.ignored_user_list`), presence & game activity status.
use super::models::*;
use crate::connections::matrix_account::{checked, client, get, session, API};
use serde_json::{json, Value};

pub async fn set_profile_name(name: &str) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 64 || trimmed.chars().any(char::is_control) {
        return Err("Use um nome com até 64 caracteres.".into());
    }
    let data = session().await?;
    let url = format!(
        "{API}/_matrix/client/v3/profile/{}/displayname",
        urlencoding::encode(&data.user_id)
    );
    let response = checked(
        client()?
            .put(url)
            .bearer_auth(&data.access_token)
            .json(&json!({ "displayname": trimmed }))
            .send()
            .await
            .map_err(|_| "Não foi possível salvar o nome.".to_string())?,
    )
    .await?;
    if !response.status().is_success() {
        return Err("O Matrix recusou alterar o nome.".into());
    }
    Ok(())
}

pub async fn set_profile_avatar(bytes: Vec<u8>, mime: &str) -> Result<String, String> {
    if bytes.is_empty() || bytes.len() > 2 * 1024 * 1024 {
        return Err("A imagem deve ter no máximo 2 MB.".into());
    }
    let content_type = match mime.trim() {
        "image/png" | "image/jpeg" | "image/webp" | "image/gif" => mime.trim(),
        _ => return Err("Use PNG, JPEG, WebP ou GIF.".into()),
    };
    let data = session().await?;
    let http = client()?;
    let up = checked(
        http.post(format!("{API}/_matrix/media/v3/upload?filename=avatar"))
            .bearer_auth(&data.access_token)
            .header("Content-Type", content_type)
            .body(bytes)
            .send()
            .await
            .map_err(|_| "Não foi possível enviar a foto.".to_string())?,
    )
    .await?;
    if !up.status().is_success() {
        return Err("O Matrix recusou a foto.".into());
    }
    let mxc = up
        .json::<Value>()
        .await
        .ok()
        .and_then(|v| v["content_uri"].as_str().map(str::to_string))
        .ok_or("Resposta de upload inválida.")?;
    let url = format!(
        "{API}/_matrix/client/v3/profile/{}/avatar_url",
        urlencoding::encode(&data.user_id)
    );
    let res = checked(
        http.put(url)
            .bearer_auth(&data.access_token)
            .json(&json!({ "avatar_url": mxc }))
            .send()
            .await
            .map_err(|_| "Não foi possível salvar a foto.".to_string())?,
    )
    .await?;
    if !res.status().is_success() {
        return Err("O Matrix recusou atualizar a foto.".into());
    }
    Ok(mxc)
}

pub async fn set_user_blocked(
    user: &str,
    blocked: bool,
    current_ignored: &[String],
) -> Result<(), String> {
    if !user_valid(user) {
        return Err("Conta Matrix inválida.".into());
    }
    let data = session().await?;
    if user == data.user_id {
        return Err("Você não pode bloquear sua própria conta.".into());
    }
    let mut map = serde_json::Map::new();
    for existing in current_ignored {
        if existing != user || blocked {
            map.insert(existing.clone(), json!({}));
        }
    }
    if blocked {
        map.insert(user.to_string(), json!({}));
    }
    let url = format!(
        "{API}/_matrix/client/v3/user/{}/account_data/m.ignored_user_list",
        urlencoding::encode(&data.user_id)
    );
    let response = checked(
        client()?
            .put(url)
            .bearer_auth(&data.access_token)
            .json(&json!({ "ignored_users": map }))
            .send()
            .await
            .map_err(|_| "Não foi possível atualizar a lista de bloqueios.".to_string())?,
    )
    .await?;
    if !response.status().is_success() {
        return Err("O Matrix recusou atualizar os bloqueios.".into());
    }
    Ok(())
}

pub async fn fetch_profile_name(user: &str) -> Result<Option<String>, String> {
    if !user_valid(user) {
        return Ok(None);
    }
    let data = session().await?;
    let val = get(
        &format!("/_matrix/client/v3/profile/{}", urlencoding::encode(user)),
        &data.access_token,
    )
    .await?;
    Ok(val.and_then(|v| {
        v["displayname"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(64).collect())
    }))
}

pub async fn set_game_activity(
    game_name: Option<&str>,
    presence: MatrixPresence,
) -> Result<(), String> {
    let data = session().await?;
    let clean_name = game_name
        .map(|s| {
            s.chars()
                .take(180)
                .map(|c| if c.is_control() { ' ' } else { c })
                .collect::<String>()
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && presence != MatrixPresence::Offline);

    let text = match (presence, clean_name) {
        (MatrixPresence::Dnd, Some(name)) => {
            Some(format!("{DND_MARKER}Jogando {name} · PeliGames"))
        }
        (MatrixPresence::Dnd, None) => Some(DND_MARKER.to_string()),
        (_, Some(name)) => Some(format!("Jogando {name} · PeliGames")),
        (_, None) => None,
    };
    let mut body = json!({ "presence": presence.wire_value() });
    if let Some(msg) = text {
        body["status_msg"] = json!(msg);
    } else {
        body["status_msg"] = json!("");
    }
    let url = format!(
        "{API}/_matrix/client/v3/presence/{}/status",
        urlencoding::encode(&data.user_id)
    );
    let response = checked(
        client()?
            .put(url)
            .bearer_auth(&data.access_token)
            .json(&body)
            .send()
            .await
            .map_err(|_| "Não foi possível atualizar a atividade no Matrix.".to_string())?,
    )
    .await?;
    if !response.status().is_success() {
        return Err(format!(
            "O Matrix recusou atualizar o status (HTTP {}).",
            response.status().as_u16()
        ));
    }
    Ok(())
}
