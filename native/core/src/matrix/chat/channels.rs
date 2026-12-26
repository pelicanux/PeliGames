//! Matrix channels & room management: state summary, join, kick/ban moderation,
//! joined members, channel create/delete, supporter premium verification, and space room list.
use super::models::*;
use crate::connections::discord_account::matrix_premium_request;
use crate::connections::matrix_account::{checked, client, get, session, API};
use reqwest::StatusCode;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub async fn room_state_summary(room: &str) -> Result<RoomStateSummary, String> {
    let data = session().await?;
    let events_val = get(
        &format!("/_matrix/client/v3/rooms/{}/state", room_path(room)?),
        &data.access_token,
    )
    .await?
    .ok_or("Não foi possível ler o estado do canal.")?;
    let events = list(&events_val).to_vec();
    let now = now_ms();
    let mut name = String::new();
    let mut topic = String::new();
    let mut room_type = None;
    let mut encrypted = false;
    let mut display_names_map = HashMap::new();
    let mut call_members = HashMap::new();
    let mut space_children = HashMap::new();
    display_names(&events, &mut display_names_map);
    for ev in &events {
        let kind = ev["type"].as_str().unwrap_or("");
        let sk = ev["state_key"].as_str().unwrap_or("");
        match kind {
            "m.room.name" if sk.is_empty() => {
                name = ev["content"]["name"].as_str().unwrap_or("").to_string();
            }
            "m.room.topic" if sk.is_empty() => {
                topic = ev["content"]["topic"].as_str().unwrap_or("").to_string();
            }
            "m.room.create" if sk.is_empty() => {
                room_type = ev["content"]["type"].as_str().map(str::to_string);
            }
            "m.room.encryption" if sk.is_empty() => encrypted = true,
            "m.space.child" if !sk.is_empty() => {
                let valid_child = ev["content"].as_object().is_some_and(|m| !m.is_empty());
                space_children.insert(
                    sk.to_string(),
                    valid_child.then(|| ev["content"]["order"].as_str().unwrap_or("").to_string()),
                );
            }
            k if is_call_member_event(k) => {
                if let Some((key, entries)) = parse_call_member_event(ev, now) {
                    if !entries.is_empty() {
                        call_members.insert(key, entries);
                    }
                }
            }
            _ => {}
        }
    }
    let (my_power, levels) = power_of_user(&events, &data.user_id);
    let creators = privileged_creators(&events).unwrap_or_default();
    Ok(RoomStateSummary {
        name,
        topic,
        room_type,
        encrypted,
        state_events: events,
        display_names: display_names_map,
        call_members,
        space_children,
        my_power,
        levels,
        creators,
    })
}

pub async fn join_room(room: &str) -> Result<(), String> {
    let data = session().await?;
    let url = format!("{API}/_matrix/client/v3/rooms/{}/join", room_path(room)?);
    let response = checked(
        client()?
            .post(url)
            .bearer_auth(&data.access_token)
            .json(&json!({}))
            .send()
            .await
            .map_err(|_| "Não foi possível entrar no canal.".to_string())?,
    )
    .await?;
    if response.status() == StatusCode::FORBIDDEN {
        return Err("Seu acesso a este canal exige convite ou cargo no servidor.".into());
    }
    if !response.status().is_success() {
        return Err(format!(
            "O Matrix recusou entrar no canal (HTTP {}).",
            response.status().as_u16()
        ));
    }
    Ok(())
}

pub async fn moderate_user(
    room: &str,
    user: &str,
    ban: bool,
    reason: Option<&str>,
) -> Result<(), String> {
    if !user_valid(user) {
        return Err("Conta Matrix inválida.".into());
    }
    let data = session().await?;
    let action = if ban { "ban" } else { "kick" };
    let url = format!("{API}/_matrix/client/v3/rooms/{}/{action}", room_path(room)?);
    let mut body = json!({ "user_id": user });
    if let Some(reason) = reason.map(str::trim).filter(|r| !r.is_empty()) {
        body["reason"] = json!(reason);
    }
    let res = checked(
        client()?
            .post(url)
            .bearer_auth(&data.access_token)
            .json(&body)
            .send()
            .await
            .map_err(|_| "Não foi possível moderar o usuário.".to_string())?,
    )
    .await?;
    if !res.status().is_success() {
        return Err("O Matrix recusou a ação de moderação.".into());
    }
    Ok(())
}

pub async fn joined_members(room: &str) -> Result<HashMap<String, String>, String> {
    let data = session().await?;
    let val = get(
        &format!("/_matrix/client/v3/rooms/{}/joined_members", room_path(room)?),
        &data.access_token,
    )
    .await?
    .unwrap_or(Value::Null);
    let mut names = HashMap::new();
    if let Some(joined) = val["joined"].as_object() {
        for (user, info) in joined {
            if let Some(name) = info["display_name"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                names.insert(user.clone(), name.chars().take(64).collect());
            }
        }
    }
    Ok(names)
}

/// Converts a `/hierarchy` response and `/joined_rooms` set into the community's
/// ordered channel list, matching the original Tauri `matrix_chat_rooms` + `loadRooms`.
pub fn community_rooms_from_hierarchy(
    hierarchy: &Value,
    joined_set: &HashSet<String>,
    premium_state: Option<(&str, Option<&str>)>,
) -> Vec<RoomInfo> {
    let mut rooms = Vec::new();
    let mut seen_premium = false;
    for raw in list(&hierarchy["rooms"]) {
        let Some(room_id) = raw["room_id"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let room_type = raw["room_type"].as_str().map(str::to_string);
        if room_type.as_deref() == Some("m.space") || room_id == ROOM {
            continue;
        }
        if room_id == PREMIUM_ROOM {
            seen_premium = true;
        }
        let name = raw["name"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                raw["canonical_alias"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or(room_id)
            .to_string();
        let topic = raw["topic"].as_str().unwrap_or("").to_string();
        let encrypted = raw["encryption"].as_str().is_some();
        rooms.push(RoomInfo {
            room_id: room_id.to_string(),
            name,
            topic,
            room_type,
            order: None,
            encrypted,
            joined: joined_set.contains(room_id),
            can_invite: false,
            can_redact: false,
            can_kick: false,
            can_ban: false,
            can_manage: false,
            can_send: false,
            my_power: 0,
            creator_or_unlimited: false,
        });
    }
    if !seen_premium
        && joined_set.contains(PREMIUM_ROOM)
        && let Some((name, topic)) = premium_state
    {
        rooms.push(RoomInfo {
            room_id: PREMIUM_ROOM.to_string(),
            name: name.to_string(),
            topic: topic.unwrap_or("").to_string(),
            room_type: None,
            order: None,
            encrypted: false,
            joined: true,
            can_invite: false,
            can_redact: false,
            can_kick: false,
            can_ban: false,
            can_manage: false,
            can_send: false,
            my_power: 0,
            creator_or_unlimited: false,
        });
    }
    rooms
}

/// Fetches the community Space hierarchy (`/_matrix/client/v1/rooms/{root}/hierarchy`)
/// and joined rooms, preserving server order and adding `PREMIUM_ROOM` only when joined.
pub async fn fetch_community_rooms() -> Result<Vec<RoomInfo>, String> {
    let data = session().await?;
    let root = room_path(ROOM)?;
    let hierarchy = get(
        &format!("/_matrix/client/v1/rooms/{root}/hierarchy?limit=50&max_depth=1"),
        &data.access_token,
    )
    .await?
    .unwrap_or_else(|| json!({ "rooms": [] }));

    let mut joined_set = HashSet::new();
    if let Ok(Some(joined)) = get("/_matrix/client/v3/joined_rooms", &data.access_token).await {
        for r in list(&joined["joined_rooms"]) {
            if let Some(id) = r.as_str() {
                joined_set.insert(id.to_string());
            }
        }
    }

    let already_listed = list(&hierarchy["rooms"])
        .iter()
        .any(|r| r["room_id"] == PREMIUM_ROOM);
    let mut premium_name: Option<String> = None;
    let mut premium_topic: Option<String> = None;
    if !already_listed && joined_set.contains(PREMIUM_ROOM) {
        let encoded = room_path(PREMIUM_ROOM)?;
        if let Ok(Some(name_val)) = get(
            &format!("/_matrix/client/v3/rooms/{encoded}/state/m.room.name"),
            &data.access_token,
        )
        .await
        {
            let name = name_val["name"].as_str().unwrap_or(PREMIUM_ROOM).to_string();
            let topic_val = get(
                &format!("/_matrix/client/v3/rooms/{encoded}/state/m.room.topic"),
                &data.access_token,
            )
            .await
            .ok()
            .flatten();
            premium_topic = topic_val
                .as_ref()
                .and_then(|v| v["topic"].as_str())
                .map(str::to_string);
            premium_name = Some(name);
        }
    }

    Ok(community_rooms_from_hierarchy(
        &hierarchy,
        &joined_set,
        premium_name
            .as_deref()
            .map(|n| (n, premium_topic.as_deref())),
    ))
}

#[cfg(test)]
mod hierarchy_tests {
    use super::*;

    #[test]
    fn hierarchy_preserves_order_excludes_spaces_and_gates_premium_on_joined() {
        let hierarchy = json!({
            "rooms": [
                { "room_id": ROOM, "name": "PeliGames", "room_type": "m.space" },
                { "room_id": "!chat2:matrix.org", "name": "Avisos" },
                { "room_id": "!chat1:matrix.org", "name": "Geral" },
                { "room_id": "!subspace:matrix.org", "name": "Sub", "room_type": "m.space" },
                { "room_id": "!voice1:matrix.org", "name": "Voz", "room_type": "org.matrix.msc3417.call" }
            ]
        });
        let unjoined = HashSet::from(["!chat1:matrix.org".to_string()]);
        let rooms = community_rooms_from_hierarchy(&hierarchy, &unjoined, Some(("Apoiadores", None)));
        let ids: Vec<&str> = rooms.iter().map(|r| r.room_id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["!chat2:matrix.org", "!chat1:matrix.org", "!voice1:matrix.org"]
        );
        assert!(!rooms[0].joined);
        assert!(rooms[1].joined);

        let with_premium = HashSet::from([
            "!chat1:matrix.org".to_string(),
            PREMIUM_ROOM.to_string(),
        ]);
        let rooms_p = community_rooms_from_hierarchy(
            &hierarchy,
            &with_premium,
            Some(("Apoiadores", Some("VIP"))),
        );
        assert_eq!(rooms_p.last().unwrap().room_id, PREMIUM_ROOM);
        assert_eq!(rooms_p.last().unwrap().name, "Apoiadores");
        assert_eq!(rooms_p.last().unwrap().topic, "VIP");
    }
}

pub async fn create_channel(name: &str, voice: bool) -> Result<String, String> {
    let name = channel_name(name)?;
    let data = session().await?;
    let http = client()?;
    let room_state = get(
        &format!("/_matrix/client/v3/rooms/{}/state", room_path(ROOM)?),
        &data.access_token,
    )
    .await?
    .ok_or("Entre na comunidade antes de criar canais.")?;
    let events = list(&room_state);
    let (_, levels) = power_of_user(events, &data.user_id);
    let community_users = levels["users"].as_object().cloned().unwrap_or_default();
    let create_ev = events
        .iter()
        .find(|e| e["type"] == "m.room.create" && e["state_key"] == "");
    let room_version = create_ev
        .and_then(|e| e["content"]["room_version"].as_str())
        .unwrap_or("11");
    let body = channel_body(&name, voice, &community_users, &data.user_id, room_version);
    let response = checked(
        http.post(format!("{API}/_matrix/client/v3/createRoom"))
            .bearer_auth(&data.access_token)
            .json(&body)
            .send()
            .await
            .map_err(|_| "Não foi possível conectar ao Matrix.".to_string())?,
    )
    .await?;
    let status = response.status().as_u16();
    let val: Value = response.json().await.unwrap_or(Value::Null);
    if !(200..300).contains(&status) {
        return Err(channel_creation_error(status, &val));
    }
    let new_room = val["room_id"]
        .as_str()
        .ok_or("Canal criado sem identificador.")?
        .to_string();
    let child_url = format!(
        "{API}/_matrix/client/v3/rooms/{}/state/m.space.child/{}",
        room_path(ROOM)?,
        room_path(&new_room)?
    );
    let child_res = checked(
        http.put(child_url)
            .bearer_auth(&data.access_token)
            .json(&json!({ "via": ["matrix.org"] }))
            .send()
            .await
            .map_err(|_| "Não foi possível vincular o canal ao servidor.".to_string())?,
    )
    .await?;
    if !child_res.status().is_success() {
        return Err("Canal criado, mas sem permissão para adicioná-lo à comunidade.".into());
    }
    Ok(new_room)
}

pub async fn delete_channel(room: &str) -> Result<(), String> {
    if room == ROOM || room == PREMIUM_ROOM {
        return Err("Este canal faz parte fixa da comunidade e não pode ser removido.".into());
    }
    let data = session().await?;
    let http = client()?;
    let child_url = format!(
        "{API}/_matrix/client/v3/rooms/{}/state/m.space.child/{}",
        room_path(ROOM)?,
        room_path(room)?
    );
    let res = checked(
        http.put(child_url)
            .bearer_auth(&data.access_token)
            .json(&json!({}))
            .send()
            .await
            .map_err(|_| "Não foi possível remover o canal da comunidade.".to_string())?,
    )
    .await?;
    if !res.status().is_success() {
        return Err("O Matrix não autorizou remover este canal da comunidade.".into());
    }
    if let Ok(leave_res) = http
        .post(format!(
            "{API}/_matrix/client/v3/rooms/{}/leave",
            room_path(room)?
        ))
        .bearer_auth(&data.access_token)
        .json(&json!({}))
        .send()
        .await
    {
        let _ = checked(leave_res).await;
    }
    Ok(())
}

pub async fn premium_access() -> Result<PremiumAccess, String> {
    let data = session().await?;
    let challenge =
        matrix_premium_request("matrix/challenge", &json!({ "matrixUserId": data.user_id })).await;
    if let Ok(challenge_val) = challenge {
        let code = challenge_val["code"].as_str().unwrap_or("");
        if !code.is_empty() {
            let txn = uuid::Uuid::new_v4().simple().to_string();
            let send_url = format!(
                "{API}/_matrix/client/v3/rooms/{}/send/m.room.message/{txn}",
                room_path(PREMIUM_ROOM)?
            );
            let _ = client()?
                .put(send_url)
                .bearer_auth(&data.access_token)
                .json(&json!({ "msgtype": "m.text", "body": code }))
                .send()
                .await;
            if let Ok(confirm) = matrix_premium_request(
                "matrix/confirm",
                &json!({ "matrixUserId": data.user_id, "code": code }),
            )
            .await
            {
                if confirm["allowed"].as_bool() == Some(true) {
                    return Ok(PremiumAccess {
                        allowed: true,
                        reason: None,
                    });
                }
            }
        }
    }
    let member = get(
        &format!(
            "/_matrix/client/v3/rooms/{}/state/m.room.member/{}",
            room_path(PREMIUM_ROOM)?,
            urlencoding::encode(&data.user_id)
        ),
        &data.access_token,
    )
    .await?;
    if member.as_ref().is_some_and(|m| m["membership"] == "join") {
        return Ok(PremiumAccess {
            allowed: true,
            reason: None,
        });
    }
    Ok(PremiumAccess {
        allowed: false,
        reason: Some(
            "Canal exclusivo para apoiadores do PeliGames no Discord ou membros convidados."
                .into(),
        ),
    })
}

pub fn community_rooms_from_state(
    joined_rooms: &HashMap<String, RoomStateSummary>,
    joined_set: &HashSet<String>,
    me: &str,
    user_is_supporter: bool,
) -> Vec<RoomInfo> {
    let mut order_map: HashMap<String, Option<String>> = HashMap::new();
    let mut ids: Vec<String> = Vec::new();
    if let Some(root) = joined_rooms.get(ROOM) {
        for (child, ord) in &root.space_children {
            if let Some(o) = ord {
                order_map.insert(child.clone(), Some(o.clone()));
                if child != ROOM && !ids.contains(child) {
                    ids.push(child.clone());
                }
            }
        }
    }
    if (user_is_supporter || joined_set.contains(PREMIUM_ROOM))
        && !ids.contains(&PREMIUM_ROOM.to_string())
    {
        ids.push(PREMIUM_ROOM.to_string());
    }

    let mut result = Vec::new();
    for id in ids {
        let joined = joined_set.contains(&id);
        let summary = joined_rooms.get(&id);
        let (name, topic, room_type, encrypted, my_power, levels, creators) = match summary {
            Some(s) => (
                if s.name.is_empty() {
                    if id == ROOM {
                        "Comunidade PeliGames".into()
                    } else if id == PREMIUM_ROOM {
                        "apoiadores".into()
                    } else {
                        id.clone()
                    }
                } else {
                    s.name.clone()
                },
                s.topic.clone(),
                s.room_type.clone(),
                s.encrypted,
                s.my_power,
                s.levels.clone(),
                s.creators.clone(),
            ),
            None => (
                if id == PREMIUM_ROOM {
                    "apoiadores".into()
                } else {
                    id.clone()
                },
                String::new(),
                None,
                false,
                0,
                Value::Null,
                Vec::new(),
            ),
        };
        let state_need = |k: &str| {
            levels["events"][k]
                .as_i64()
                .unwrap_or_else(|| levels["state_default"].as_i64().unwrap_or(50))
        };
        let events_default = levels["events_default"].as_i64().unwrap_or(0);
        let send_need = levels["events"]["m.room.message"]
            .as_i64()
            .unwrap_or(events_default);
        let info = RoomInfo {
            room_id: id.clone(),
            name,
            topic,
            room_type,
            order: order_map.get(&id).cloned().unwrap_or(None),
            encrypted,
            joined,
            can_invite: my_power >= levels["invite"].as_i64().unwrap_or(0),
            can_redact: my_power >= levels["redact"].as_i64().unwrap_or(50),
            can_kick: my_power >= levels["kick"].as_i64().unwrap_or(50),
            can_ban: my_power >= levels["ban"].as_i64().unwrap_or(50),
            can_manage: my_power >= state_need("m.room.name")
                || my_power >= levels["events"]["m.room.power_levels"].as_i64().unwrap_or(100),
            can_send: joined && my_power >= send_need,
            my_power,
            creator_or_unlimited: creators.iter().any(|c| c == me) || my_power >= UNLIMITED,
        };
        if !info.is_space() {
            result.push(info);
        }
    }
    result.sort_by(|a, b| {
        if a.room_id == ROOM {
            return std::cmp::Ordering::Less;
        }
        if b.room_id == ROOM {
            return std::cmp::Ordering::Greater;
        }
        a.is_voice()
            .cmp(&b.is_voice())
            .then_with(|| {
                a.order
                    .as_deref()
                    .unwrap_or("~")
                    .cmp(b.order.as_deref().unwrap_or("~"))
            })
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_summary(name: &str, room_type: Option<&str>) -> RoomStateSummary {
        RoomStateSummary {
            name: name.into(),
            topic: String::new(),
            room_type: room_type.map(str::to_string),
            encrypted: false,
            state_events: Vec::new(),
            display_names: HashMap::new(),
            call_members: HashMap::new(),
            space_children: HashMap::new(),
            my_power: 0,
            levels: Value::Null,
            creators: Vec::new(),
        }
    }

    #[test]
    fn community_rooms_excludes_space_root_and_unrelated_dms() {
        let mut summaries = HashMap::new();
        let mut root = empty_summary("Pelicanux", Some("m.space"));
        root.space_children
            .insert("!chat:matrix.org".into(), Some("01".into()));
        root.space_children
            .insert("!voice:matrix.org".into(), Some("02".into()));
        root.space_children
            .insert("!removed:matrix.org".into(), None);
        summaries.insert(ROOM.into(), root);
        summaries.insert("!chat:matrix.org".into(), empty_summary(">_Chat tty", None));
        summaries.insert(
            "!voice:matrix.org".into(),
            empty_summary("games", Some(VOICE_ROOM_TYPE)),
        );
        summaries.insert("!dm:matrix.org".into(), empty_summary("Matrix.org", None));

        let joined: HashSet<String> = [ROOM, "!chat:matrix.org", "!dm:matrix.org"]
            .into_iter()
            .map(str::to_string)
            .collect();

        let rooms = community_rooms_from_state(&summaries, &joined, "@me:matrix.org", false);
        let ids: Vec<&str> = rooms.iter().map(|r| r.room_id.as_str()).collect();
        assert_eq!(ids, vec!["!chat:matrix.org", "!voice:matrix.org"]);
    }
}
