//! Matrix `/sync` long-polling and response normalization.
use super::models::*;
use crate::matrix::{friends::FriendNews, temporary::TemporaryNews};
use crate::connections::matrix_account::{checked, client, forget, session, Session, API};
use reqwest::StatusCode;
use serde_json::{json, Value};
use std::{collections::HashMap, time::Duration};

pub fn normalize_sync(value: &Value, me: &str, filter_id: Option<String>) -> SyncResult {
    let now = now_ms();
    let next_batch = value["next_batch"].as_str().unwrap_or("").to_string();
    let mut presence = HashMap::new();
    for event in list(&value["presence"]["events"]) {
        if let Some((user, state, status)) = decode_presence(event) {
            presence.insert(user, (state, status));
        }
    }
    let mut ignored_users = None;
    for event in list(&value["account_data"]["events"]) {
        if event["type"] == "m.ignored_user_list" {
            let mut list_users: Vec<String> = event["content"]["ignored_users"]
                .as_object()
                .into_iter()
                .flat_map(|map| map.keys().cloned())
                .filter(|u| user_valid(u))
                .collect();
            list_users.sort();
            ignored_users = Some(list_users);
        }
    }
    let mut joined = Vec::new();
    if let Some(rooms) = value["rooms"]["join"].as_object() {
        for (room_id, room_val) in rooms {
            let state_events: Vec<Value> = list(&room_val["state"]["events"]).to_vec();
            let raw_timeline: Vec<Value> = list(&room_val["timeline"]["events"]).to_vec();
            let mut all_state = state_events.clone();
            for ev in &raw_timeline {
                if ev.get("state_key").is_some() {
                    all_state.push(ev.clone());
                }
            }
            let mut name = None;
            let mut topic = None;
            let mut room_type = None;
            let mut encrypted = false;
            let mut space_children = HashMap::new();
            let mut power_levels_ev = None;
            let mut create_event = None;
            let mut names_map = HashMap::new();
            let mut joined_users = Vec::new();
            let mut left_users = Vec::new();
            let mut call_members_updates = HashMap::new();
            display_names(&all_state, &mut names_map);
            for ev in &all_state {
                let kind = ev["type"].as_str().unwrap_or("");
                let sk = ev["state_key"].as_str().unwrap_or("");
                match kind {
                    "m.room.name" if sk.is_empty() => {
                        name = Some(ev["content"]["name"].as_str().unwrap_or("").to_string());
                    }
                    "m.room.topic" if sk.is_empty() => {
                        topic = Some(ev["content"]["topic"].as_str().unwrap_or("").to_string());
                    }
                    "m.room.create" if sk.is_empty() => {
                        create_event = Some(ev.clone());
                        room_type = Some(ev["content"]["type"].as_str().map(str::to_string));
                    }
                    "m.room.encryption" if sk.is_empty() => {
                        encrypted = true;
                    }
                    "m.room.power_levels" if sk.is_empty() => {
                        power_levels_ev = Some(ev.clone());
                    }
                    "m.space.child" if !sk.is_empty() => {
                        let valid_child = ev["content"].as_object().is_some_and(|m| !m.is_empty());
                        space_children.insert(
                            sk.to_string(),
                            valid_child
                                .then(|| ev["content"]["order"].as_str().unwrap_or("").to_string()),
                        );
                    }
                    "m.room.member" if user_valid(sk) => {
                        match ev["content"]["membership"].as_str() {
                            Some("join") => joined_users.push(sk.to_string()),
                            Some("leave" | "ban") => left_users.push(sk.to_string()),
                            _ => {}
                        }
                    }
                    k if is_call_member_event(k) => {
                        if let Some((key, entries)) = parse_call_member_event(ev, now) {
                            call_members_updates.insert(key, entries);
                        }
                    }
                    _ => {}
                }
            }
            let mut timeline_events = Vec::new();
            let mut mention_alerts = Vec::new();
            for ev in &raw_timeline {
                if let Some(item) = chat_event(ev) {
                    if let TimelineItem::Message(ref msg) = item {
                        if msg.sender != me {
                            let me_local = me
                                .strip_prefix('@')
                                .and_then(|s| s.split(':').next())
                                .unwrap_or(me);
                            let mentioned = msg.body.contains(me)
                                || (!me_local.is_empty()
                                    && msg
                                        .body
                                        .to_lowercase()
                                        .contains(&format!("@{me_local}").to_lowercase()));
                            if mentioned {
                                mention_alerts.push((
                                    msg.id.clone(),
                                    msg.sender.clone(),
                                    msg.body.clone(),
                                ));
                            }
                        }
                    }
                    timeline_events.push(item);
                }
            }
            let mut typing_users = None;
            for ev in list(&room_val["ephemeral"]["events"]) {
                if ev["type"] == "m.typing" {
                    let users: Vec<String> = list(&ev["content"]["user_ids"])
                        .iter()
                        .filter_map(Value::as_str)
                        .filter(|u| *u != me && user_valid(u))
                        .map(str::to_string)
                        .collect();
                    typing_users = Some(users);
                }
            }
            let unread_count = room_val["unread_notifications"]["notification_count"].as_u64();
            let highlight_count = room_val["unread_notifications"]["highlight_count"].as_u64();
            let timeline_prev_batch = room_val["timeline"]["prev_batch"]
                .as_str()
                .map(str::to_string);
            joined.push(RoomSyncDelta {
                room_id: room_id.clone(),
                name,
                topic,
                room_type,
                encrypted,
                space_children,
                power_levels: power_levels_ev,
                create_event,
                state_events: all_state,
                timeline_events,
                timeline_prev_batch,
                display_names: names_map,
                joined_users,
                left_users,
                call_members_updates,
                typing_users,
                unread_count,
                highlight_count,
                mention_alerts,
            });
        }
    }
    let invited_rooms = value["rooms"]["invite"]
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    let left_rooms = value["rooms"]["leave"]
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();

    SyncResult {
        friends: FriendNews::read(value, me),
        temporary: TemporaryNews::read(value),
        next_batch,
        filter_id,
        me: me.to_string(),
        presence,
        ignored_users,
        joined,
        invited_rooms,
        left_rooms,
    }
}

async fn ensure_filter(http: &reqwest::Client, data: &Session) -> Option<String> {
    let filter = json!({
        "room": {
            "state": { "lazy_load_members": false },
            "timeline": { "lazy_load_members": false, "limit": 50 },
            "ephemeral": { "types": ["m.typing"] }
        }
    });
    let url = format!(
        "{API}/_matrix/client/v3/user/{}/filter",
        urlencoding::encode(&data.user_id)
    );
    let response = http
        .post(url)
        .bearer_auth(&data.access_token)
        .json(&filter)
        .send()
        .await
        .ok()?;
    let response = checked(response).await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    response.json::<Value>().await.ok()?["filter_id"]
        .as_str()
        .map(str::to_string)
}

/// Without `set_presence` the server marks the account online on every request, so
/// the chosen presence travels with each one.
fn sync_url(
    since: Option<&str>,
    timeout_ms: u64,
    filter_id: Option<&str>,
    presence: MatrixPresence,
) -> String {
    let mut url = format!(
        "{API}/_matrix/client/v3/sync?timeout={timeout_ms}&set_presence={}",
        presence.wire_value()
    );
    if let Some(since) = since.filter(|s| !s.is_empty()) {
        url.push_str(&format!("&since={}", urlencoding::encode(since)));
    }
    if let Some(filter_id) = filter_id {
        url.push_str(&format!("&filter={}", urlencoding::encode(filter_id)));
    }
    url
}

pub async fn sync_once(
    since: Option<&str>,
    timeout_ms: u64,
    cached_filter: Option<String>,
    presence: MatrixPresence,
) -> Result<SyncResult, SyncError> {
    let data = session().await.map_err(SyncError::ExpiredSession)?;
    let http = client().map_err(SyncError::Network)?;
    let filter_id = match cached_filter {
        Some(f) => Some(f),
        None => ensure_filter(&http, &data).await,
    };
    let url = sync_url(since, timeout_ms, filter_id.as_deref(), presence);
    let response = http
        .get(url)
        .timeout(Duration::from_millis(timeout_ms + 15_000))
        .bearer_auth(&data.access_token)
        .send()
        .await
        .map_err(|_| SyncError::Network("Sem conexão com o Matrix.".into()))?;
    if response.status() == StatusCode::UNAUTHORIZED {
        let _ = forget().await;
        return Err(SyncError::ExpiredSession(
            "Sessão Matrix expirada. Reconecte sua conta.".into(),
        ));
    }
    if response.status() == StatusCode::TOO_MANY_REQUESTS {
        let body = response.json::<Value>().await.unwrap_or(Value::Null);
        let wait_ms = body["retry_after_ms"]
            .as_u64()
            .unwrap_or(5000)
            .clamp(1000, 60_000);
        return Err(SyncError::RateLimited(Duration::from_millis(wait_ms)));
    }
    if !response.status().is_success() {
        return Err(SyncError::Server(format!(
            "Matrix sync respondeu HTTP {}.",
            response.status().as_u16()
        )));
    }
    let value: Value = response
        .json()
        .await
        .map_err(|_| SyncError::Server("Resposta sync inválida.".into()))?;
    Ok(normalize_sync(&value, &data.user_id, filter_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sync_request_carries_the_chosen_presence() {
        for (presence, wire) in [
            (MatrixPresence::Online, "online"),
            (MatrixPresence::Idle, "unavailable"),
            (MatrixPresence::Dnd, "unavailable"),
            (MatrixPresence::Offline, "offline"),
        ] {
            // First request, long poll, and long poll with the cached filter.
            for (since, timeout, filter) in [
                (None, 0, None),
                (Some("s1&set_presence=online"), 20_000, None),
                (Some("s2"), 20_000, Some("f/1")),
            ] {
                let url = reqwest::Url::parse(&sync_url(since, timeout, filter, presence)).unwrap();
                let values = |name: &str| -> Vec<String> {
                    url.query_pairs()
                        .filter(|(key, _)| key == name)
                        .map(|(_, value)| value.into_owned())
                        .collect()
                };
                assert_eq!(values("set_presence"), [wire], "{presence:?}");
                assert_eq!(values("since"), since.into_iter().collect::<Vec<_>>());
                assert_eq!(values("filter"), filter.into_iter().collect::<Vec<_>>());
                assert_eq!(values("timeout"), [timeout.to_string()]);
            }
        }
    }

    #[test]
    fn normalizes_timeline_edits_reactions_presence_and_call_members() {
        let now = now_ms();
        let sync = json!({
            "next_batch": "s42",
            "presence": {
                "events": [
                    { "type": "m.presence", "sender": "@bob:matrix.org", "content": { "presence": "unavailable", "status_msg": format!("{DND_MARKER}Jogando Elden Ring · PeliGames") } },
                    { "type": "m.presence", "sender": "@carol:matrix.org", "content": { "presence": "unavailable", "status_msg": "" } }
                ]
            },
            "rooms": {
                "join": {
                    "!voice:matrix.org": {
                        "state": {
                            "events": [
                                { "type": "m.room.create", "state_key": "", "sender": "@alice:matrix.org", "content": { "type": "org.matrix.msc3417.call", "room_version": "12" } },
                                { "type": "org.matrix.msc3401.call.member", "state_key": "_@bob:matrix.org_DEV1_m.call", "sender": "@bob:matrix.org", "origin_server_ts": now, "content": { "application": "m.call", "device_id": "DEV1", "expires_ts": now + 60_000 } }
                            ]
                        },
                        "timeline": {
                            "prev_batch": "p1",
                            "events": [
                                { "type": "m.room.message", "event_id": "$m1", "sender": "@bob:matrix.org", "origin_server_ts": 100, "content": { "msgtype": "m.text", "body": "> <@alice:matrix.org> oi\n\noi @alice!" , "m.relates_to": { "m.in_reply_to": { "event_id": "$m0" } } } },
                                { "type": "m.reaction", "event_id": "$r1", "sender": "@carol:matrix.org", "content": { "m.relates_to": { "rel_type": "m.annotation", "event_id": "$m1", "key": "🔥" } } }
                            ]
                        }
                    }
                }
            }
        });
        let res = normalize_sync(&sync, "@alice:matrix.org", None);
        assert_eq!(res.next_batch, "s42");
        assert_eq!(res.presence["@bob:matrix.org"].0, MatrixPresence::Dnd);
        assert_eq!(res.presence["@carol:matrix.org"].0, MatrixPresence::Idle);
        let delta = &res.joined[0];
        assert_eq!(
            delta.call_members_updates["_@bob:matrix.org_DEV1_m.call"][0].user_id,
            "@bob:matrix.org"
        );
        assert_eq!(delta.mention_alerts.len(), 1);
        assert!(matches!(
            &delta.timeline_events[0],
            TimelineItem::Message(m) if m.body == "oi @alice!" && m.reply_to.as_deref() == Some("$m0")
        ));
        assert!(matches!(
            &delta.timeline_events[1],
            TimelineItem::Reaction { key, .. } if key == "🔥"
        ));
    }
}
