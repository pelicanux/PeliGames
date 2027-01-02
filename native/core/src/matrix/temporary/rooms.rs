//! Opens, reads and closes temporary rooms on the server.
use super::{Found, MARK, NOTICE, Notice, TemporaryNews, found};
use crate::{
    connections::matrix_account::{API, Session, checked, client, get, session},
    matrix::chat::{
        ChannelKind, create_room, leave_room, list, now_ms, redact_event, room_blueprint, room_path,
    },
};
use reqwest::StatusCode;
use serde_json::{Value, json};

/// How far back a notice is looked for.
const RECENT_MS: i64 = 24 * 60 * 60 * 1000;

/// Makes the room of a voice channel into a temporary one of `owner`.
fn temporary(mut room: Value, owner: &str) -> Value {
    room["creation_content"][MARK] = json!(true);
    // Who is not inside can still see who is.
    if let Some(state) = room["initial_state"].as_array_mut() {
        state.push(json!({ "type": "m.room.history_visibility", "state_key": "",
            "content": { "history_visibility": "world_readable" } }));
    }
    let levels = &mut room["power_level_content_override"];
    // Anyone inside lets the others in, also after the owner leaves.
    levels["invite"] = json!(0);
    // It is only for voice: what was written would be seen by anyone.
    levels["events_default"] = json!(50);
    let version = room["room_version"].as_str().and_then(|version| version.parse::<u32>().ok());
    // Since version 12 the owner can do everything and is not in the list.
    if version.is_none_or(|version| version < 12) {
        room["power_level_content_override"]["users"][owner] = json!(100);
    }
    room
}

/// Opens a room and tells about it in those of `places` where this account may write. Returns the
/// room and its notices.
pub async fn open_temporary_room(
    name: &str,
    places: &[String],
) -> Result<(String, Vec<Notice>), String> {
    let data = session().await?;
    let blueprint = room_blueprint(name, ChannelKind::Voice, &data).await?;
    let room = create_room(&temporary(blueprint, &data.user_id), &data).await?;
    let mut notices = vec![];
    for place in places {
        if let Some(event) = tell(place, &room, &data).await {
            notices.push(Notice { place: place.clone(), event });
        }
    }
    if notices.is_empty() {
        let _ = leave_room(&room).await;
        return Err("Não foi possível avisar a comunidade sobre a sala de voz.".into());
    }
    Ok((room, notices))
}

async fn tell(place: &str, room: &str, data: &Session) -> Option<String> {
    let transaction = uuid::Uuid::new_v4().simple();
    let path = room_path(place).ok()?;
    let url = format!("{API}/_matrix/client/v3/rooms/{path}/send/{NOTICE}/{transaction}");
    let request = client().ok()?.put(url).bearer_auth(&data.access_token);
    let response = checked(request.json(&json!({ "room": room })).send().await.ok()?).await.ok()?;
    let sent: Value = response.error_for_status().ok()?.json().await.ok()?;
    sent["event_id"].as_str().map(str::to_owned)
}

/// The recent notices in `places`, from before this session, and the places that did not answer.
pub async fn find_temporary_rooms(places: &[String]) -> (TemporaryNews, Vec<String>) {
    let mut news = TemporaryNews::default();
    let Ok(data) = session().await else {
        return (news, places.to_vec());
    };
    let filter = json!({ "types": [NOTICE] }).to_string();
    let filter = urlencoding::encode(&filter);
    let mut silent = vec![];
    for place in places {
        let Ok(path) = room_path(place) else { continue };
        let path =
            format!("/_matrix/client/v3/rooms/{path}/messages?dir=b&limit=30&filter={filter}");
        let Ok(page) = get(&path, &data.access_token).await else {
            silent.push(place.clone());
            continue;
        };
        let page = page.unwrap_or_default();
        let mut events = list(&page["chunk"]).to_vec();
        events.retain(|event| {
            event["origin_server_ts"].as_i64().is_some_and(|sent| now_ms() - sent < RECENT_MS)
        });
        news.read_events(place, &events);
    }
    (news, silent)
}

/// What a room says about itself, or `None` when it is not a temporary one anymore.
pub async fn inspect_temporary_room(room: &str) -> Result<Option<Found>, String> {
    let data = session().await?;
    let url = format!("{API}/_matrix/client/v3/rooms/{}/state", room_path(room)?);
    let failed = |_| "Não foi possível ver a sala de voz.".to_string();
    let request = client()?.get(url).bearer_auth(&data.access_token);
    let response = checked(request.send().await.map_err(failed)?).await?;
    // The server forgets a room that everybody left.
    if matches!(response.status(), StatusCode::NOT_FOUND | StatusCode::FORBIDDEN) {
        return Ok(None);
    }
    let state = response.error_for_status().map_err(failed)?.json::<Value>().await;
    Ok(found(list(&state.map_err(failed)?), now_ms()))
}

/// Takes the notices back, which closes the room for everybody.
pub async fn close_temporary_room(notices: &[Notice]) -> Result<(), String> {
    let mut result = Ok(());
    let mut closed = false;
    for notice in notices {
        match redact_event(&notice.place, &notice.event, None).await {
            Ok(()) => closed = true,
            Err(error) => result = Err(error),
        }
    }
    // One of them is enough for who is inside to leave.
    if closed { Ok(()) } else { result }
}

pub async fn leave_temporary_room(room: &str) -> Result<(), String> {
    leave_room(room).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matrix::chat::channel_body;

    const ANA: &str = "@ana:matrix.org";

    fn room(version: &str) -> Value {
        let admins = json!({ "@dono:matrix.org": 100 });
        let admins = admins.as_object().unwrap();
        temporary(channel_body("Papo", ChannelKind::Voice, admins, ANA, version), ANA)
    }

    #[test]
    fn a_member_owns_the_room_and_the_admins_still_rule_it() {
        let room = room("11");
        assert_eq!(room["creation_content"][MARK], true);
        assert_eq!(room["creation_content"]["type"], "org.matrix.msc3417.call");
        let levels = &room["power_level_content_override"];
        assert_eq!(levels["users"], json!({ "@dono:matrix.org": 100, ANA: 100 }));
        assert_eq!((&levels["invite"], &levels["events_default"]), (&json!(0), &json!(50)));
        assert_eq!(levels["events"]["org.matrix.msc3401.call.member"], 0);
        let state = room["initial_state"].as_array().unwrap();
        assert!(
            state.iter().any(|event| event["content"]["history_visibility"] == "world_readable")
        );
    }

    #[test]
    fn a_newer_version_does_not_accept_the_owner_in_the_list() {
        assert!(room("12")["power_level_content_override"]["users"].get(ANA).is_none());
    }
}
