//! Matrix room messages: history pagination, send, edit, redact, react, typing, read receipts, and reports.
use super::models::*;
use crate::connections::matrix_account::{checked, client, get, session, API};
use serde_json::{json, Value};
use std::collections::HashMap;

pub async fn room_history(room: &str, from: Option<&str>, limit: usize) -> Result<HistoryPage, String> {
    let data = session().await?;
    let limit = limit.clamp(1, 100);
    let mut path = format!(
        "/_matrix/client/v3/rooms/{}/messages?dir=b&limit={limit}",
        room_path(room)?
    );
    if let Some(from) = from.filter(|s| !s.is_empty()) {
        path.push_str(&format!("&from={}", urlencoding::encode(from)));
    }
    let val = get(&path, &data.access_token)
        .await?
        .ok_or("Histórico indisponível.")?;
    let chunk = list(&val["chunk"]);
    let mut names = HashMap::new();
    display_names(list(&val["state"]), &mut names);
    let mut items: Vec<TimelineItem> = chunk.iter().rev().filter_map(chat_event).collect();
    if items.is_empty() {
        items = Vec::new();
    }
    Ok(HistoryPage {
        end: val["end"].as_str().map(str::to_string),
        items,
        names,
    })
}

pub async fn send_message(
    room: &str,
    body: &str,
    reply_to: Option<&str>,
    emote: bool,
    room_encrypted: bool,
) -> Result<String, String> {
    ensure_unencrypted_check(room_encrypted)?;
    let trimmed = body.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 8000 {
        return Err("Escreva uma mensagem com até 8000 caracteres.".into());
    }
    let data = session().await?;
    let txn = uuid::Uuid::new_v4().simple().to_string();
    let msgtype = if emote { "m.emote" } else { "m.text" };
    let mut content = json!({ "msgtype": msgtype, "body": trimmed });
    if let Some(reply_id) = reply_to.filter(|id| valid_id(id, '$')) {
        content["m.relates_to"] = json!({ "m.in_reply_to": { "event_id": reply_id } });
    }
    let url = format!(
        "{API}/_matrix/client/v3/rooms/{}/send/m.room.message/{txn}",
        room_path(room)?
    );
    let response = checked(
        client()?
            .put(url)
            .bearer_auth(&data.access_token)
            .json(&content)
            .send()
            .await
            .map_err(|_| "Não foi possível enviar a mensagem.".to_string())?,
    )
    .await?;
    if !response.status().is_success() {
        return Err(format!(
            "O Matrix recusou a mensagem (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let value: Value = response.json().await.map_err(|_| "Resposta inválida.".to_string())?;
    Ok(value["event_id"].as_str().unwrap_or("").to_string())
}

pub async fn edit_message(
    room: &str,
    target_event_id: &str,
    body: &str,
    room_encrypted: bool,
) -> Result<String, String> {
    ensure_unencrypted_check(room_encrypted)?;
    let trimmed = body.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 8000 {
        return Err("Escreva uma mensagem com até 8000 caracteres.".into());
    }
    let _ = event_path(target_event_id)?;
    let data = session().await?;
    let txn = uuid::Uuid::new_v4().simple().to_string();
    let content = json!({
        "msgtype": "m.text",
        "body": format!("* {trimmed}"),
        "m.new_content": { "msgtype": "m.text", "body": trimmed },
        "m.relates_to": { "rel_type": "m.replace", "event_id": target_event_id }
    });
    let url = format!(
        "{API}/_matrix/client/v3/rooms/{}/send/m.room.message/{txn}",
        room_path(room)?
    );
    let response = checked(
        client()?
            .put(url)
            .bearer_auth(&data.access_token)
            .json(&content)
            .send()
            .await
            .map_err(|_| "Não foi possível editar a mensagem.".to_string())?,
    )
    .await?;
    if !response.status().is_success() {
        return Err(format!(
            "O Matrix recusou a edição (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let value: Value = response.json().await.unwrap_or(Value::Null);
    Ok(value["event_id"].as_str().unwrap_or("").to_string())
}

pub async fn redact_event(
    room: &str,
    target_event_id: &str,
    reason: Option<&str>,
) -> Result<(), String> {
    let data = session().await?;
    let txn = uuid::Uuid::new_v4().simple().to_string();
    let url = format!(
        "{API}/_matrix/client/v3/rooms/{}/redact/{}/{txn}",
        room_path(room)?,
        event_path(target_event_id)?
    );
    let body = reason
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|r| json!({ "reason": r }))
        .unwrap_or_else(|| json!({}));
    let response = checked(
        client()?
            .put(url)
            .bearer_auth(&data.access_token)
            .json(&body)
            .send()
            .await
            .map_err(|_| "Não foi possível remover a mensagem.".to_string())?,
    )
    .await?;
    if !response.status().is_success() {
        return Err(format!(
            "O Matrix recusou remover a mensagem (HTTP {}).",
            response.status().as_u16()
        ));
    }
    Ok(())
}

pub async fn react_to_message(
    room: &str,
    target_event_id: &str,
    key: &str,
) -> Result<String, String> {
    let key = key.trim();
    if key.is_empty() || key.chars().count() > 32 {
        return Err("Reação inválida.".into());
    }
    let _ = event_path(target_event_id)?;
    let data = session().await?;
    let txn = uuid::Uuid::new_v4().simple().to_string();
    let url = format!(
        "{API}/_matrix/client/v3/rooms/{}/send/m.reaction/{txn}",
        room_path(room)?
    );
    let content = json!({
        "m.relates_to": {
            "rel_type": "m.annotation",
            "event_id": target_event_id,
            "key": key
        }
    });
    let response = checked(
        client()?
            .put(url)
            .bearer_auth(&data.access_token)
            .json(&content)
            .send()
            .await
            .map_err(|_| "Não foi possível enviar a reação.".to_string())?,
    )
    .await?;
    if !response.status().is_success() {
        return Err(format!(
            "O Matrix recusou a reação (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let val: Value = response.json().await.unwrap_or(Value::Null);
    Ok(val["event_id"].as_str().unwrap_or("").to_string())
}

pub async fn send_typing(room: &str, typing: bool) -> Result<(), String> {
    let data = session().await?;
    let url = format!(
        "{API}/_matrix/client/v3/rooms/{}/typing/{}",
        room_path(room)?,
        urlencoding::encode(&data.user_id)
    );
    let body = if typing {
        json!({ "typing": true, "timeout": 12000 })
    } else {
        json!({ "typing": false })
    };
    let _ = checked(
        client()?
            .put(url)
            .bearer_auth(&data.access_token)
            .json(&body)
            .send()
            .await
            .map_err(|_| "Falha ao enviar digitação.".to_string())?,
    )
    .await;
    Ok(())
}

pub async fn send_read_receipt(room: &str, event_id: &str) -> Result<(), String> {
    let data = session().await?;
    let url = format!(
        "{API}/_matrix/client/v3/rooms/{}/receipt/m.read/{}",
        room_path(room)?,
        event_path(event_id)?
    );
    let _ = checked(
        client()?
            .post(url)
            .bearer_auth(&data.access_token)
            .json(&json!({}))
            .send()
            .await
            .map_err(|_| "Falha ao confirmar leitura.".to_string())?,
    )
    .await;
    Ok(())
}

pub async fn report_event(room: &str, event_id: &str, reason: &str) -> Result<(), String> {
    let reason = reason.trim();
    if reason.is_empty() || reason.chars().count() > 500 {
        return Err("Informe o motivo da denúncia (até 500 caracteres).".into());
    }
    let data = session().await?;
    let url = format!(
        "{API}/_matrix/client/v3/rooms/{}/report/{}",
        room_path(room)?,
        event_path(event_id)?
    );
    let res = checked(
        client()?
            .post(url)
            .bearer_auth(&data.access_token)
            .json(&json!({ "reason": reason, "score": -100 }))
            .send()
            .await
            .map_err(|_| "Não foi possível enviar a denúncia.".to_string())?,
    )
    .await?;
    if !res.status().is_success() {
        return Err("O Matrix recusou a denúncia.".into());
    }
    Ok(())
}
