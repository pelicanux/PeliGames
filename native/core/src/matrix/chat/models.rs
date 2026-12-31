//! Matrix community domain models, ID/MXC validators, power-level helpers,
//! and pure event decoders (messages, edits, reactions, presence, MatrixRTC membership).
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    time::{SystemTime, UNIX_EPOCH},
};

pub const ROOM: &str = "!pNHMqrnxSAmcVFqrgf:matrix.org";
pub const PREMIUM_ROOM: &str = "!d6uopxWbqNBgbKYC8uTxjgvzIP4F955uQi3rerKKX2Q";
pub const VOICE_ROOM_TYPE: &str = "org.matrix.msc3417.call";
/// The type of the room where the community posts pictures of its games.
pub const GALLERY_ROOM_TYPE: &str = "io.github.pelicanux.peligames.gallery";
/// Where a picture says which game it is of.
pub(super) const GAME_KEY: &str = "io.github.pelicanux.peligames.game";
/// Where a post has its other pictures. The first one is the file of the message, which is what
/// other clients show.
pub(super) const MORE_KEY: &str = "io.github.pelicanux.peligames.more";
/// How many pictures a post may have.
pub const POST_PICTURES: usize = 10;
pub const VOICE_ROOM_TYPES: [&str; 2] = ["org.matrix.msc3417.call", "io.element.video"];
pub(super) const UNLIMITED: i64 = 1_000_000;
pub(super) const DND_MARKER: char = '\u{200b}';

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MatrixPresence {
    Online,
    Idle,
    Dnd,
    #[default]
    Offline,
}

impl MatrixPresence {
    pub fn wire_value(self) -> &'static str {
        match self {
            MatrixPresence::Online => "online",
            MatrixPresence::Idle | MatrixPresence::Dnd => "unavailable",
            MatrixPresence::Offline => "offline",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomInfo {
    pub room_id: String,
    pub name: String,
    pub topic: String,
    pub room_type: Option<String>,
    pub order: Option<String>,
    pub encrypted: bool,
    pub joined: bool,
    pub can_invite: bool,
    pub can_redact: bool,
    pub can_kick: bool,
    pub can_ban: bool,
    pub can_manage: bool,
    pub can_send: bool,
    pub my_power: i64,
    pub creator_or_unlimited: bool,
}

impl RoomInfo {
    pub fn is_voice(&self) -> bool {
        self.room_type
            .as_deref()
            .is_some_and(|t| VOICE_ROOM_TYPES.contains(&t))
    }

    pub fn is_gallery(&self) -> bool {
        self.room_type.as_deref() == Some(GALLERY_ROOM_TYPE)
    }

    pub fn is_space(&self) -> bool {
        self.room_type.as_deref() == Some("m.space")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub sender: String,
    pub ts: i64,
    pub msgtype: String,
    pub body: String,
    pub edited: bool,
    pub reply_to: Option<String>,
    pub url: Option<String>,
    pub thumbnail_url: Option<String>,
    pub mimetype: Option<String>,
    pub filename: Option<String>,
    pub size: Option<u64>,
    /// The game that a post says it is of.
    pub game: Option<String>,
    /// The pictures of a post after the first one.
    #[serde(default)]
    pub more: Vec<MorePicture>,
    pub reactions: BTreeMap<String, Vec<(String, String)>>, // key -> Vec<(user_id, event_id)>
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MorePicture {
    pub kind: MediaKind,
    pub url: String,
}

/// The file of a message, for who shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaKind {
    Picture,
    Gif,
    Video,
}

impl ChatMessage {
    /// What was written, unless it is only the name of the file.
    pub fn caption(&self) -> Option<&str> {
        let body = self.body.trim();
        let name = self.url.is_some() && self.filename.as_deref() == Some(body);
        (!body.is_empty() && !name).then_some(body)
    }

    pub fn media(&self) -> Option<MediaKind> {
        self.url.as_ref()?;
        match self.msgtype.as_str() {
            "m.image" if self.mimetype.as_deref() == Some("image/gif") => Some(MediaKind::Gif),
            "m.image" => Some(MediaKind::Picture),
            "m.video" => Some(MediaKind::Video),
            _ => None,
        }
    }

    /// The picture that was sent to stand for the file.
    pub fn preview(&self) -> Option<&str> {
        self.thumbnail_url.as_deref().filter(|url| self.url.as_deref() != Some(url))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimelineItem {
    Message(ChatMessage),
    Edit {
        target: String,
        body: String,
    },
    Redaction {
        target: String,
    },
    Reaction {
        event_id: String,
        target: String,
        key: String,
        sender: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallMemberEntry {
    pub state_key: String,
    pub user_id: String,
    pub device_id: String,
    pub expires_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomSyncDelta {
    pub room_id: String,
    pub name: Option<String>,
    pub topic: Option<String>,
    pub room_type: Option<Option<String>>,
    pub encrypted: bool,
    pub space_children: HashMap<String, Option<String>>,
    pub power_levels: Option<Value>,
    pub create_event: Option<Value>,
    pub state_events: Vec<Value>,
    pub timeline_events: Vec<TimelineItem>,
    pub timeline_prev_batch: Option<String>,
    pub display_names: HashMap<String, String>,
    pub joined_users: Vec<String>,
    pub left_users: Vec<String>,
    pub call_members_updates: HashMap<String, Vec<CallMemberEntry>>,
    pub typing_users: Option<Vec<String>>,
    pub unread_count: Option<u64>,
    pub highlight_count: Option<u64>,
    pub mention_alerts: Vec<(String, String, String)>, // (event_id, sender, body)
}

#[derive(Clone, Debug)]
pub struct SyncResult {
    pub friends: crate::matrix::friends::FriendNews,
    pub temporary: crate::matrix::temporary::TemporaryNews,
    pub next_batch: String,
    pub filter_id: Option<String>,
    pub me: String,
    pub presence: HashMap<String, (MatrixPresence, Option<String>)>,
    pub ignored_users: Option<Vec<String>>,
    pub joined: Vec<RoomSyncDelta>,
    pub invited_rooms: Vec<String>,
    pub left_rooms: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum SyncError {
    ExpiredSession(String),
    Network(String),
    RateLimited(std::time::Duration),
    Server(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PremiumAccess {
    pub allowed: bool,
    pub reason: Option<String>,
}

#[derive(Clone, Debug)]
pub struct RoomStateSummary {
    pub name: String,
    pub topic: String,
    pub room_type: Option<String>,
    pub encrypted: bool,
    pub state_events: Vec<Value>,
    pub display_names: HashMap<String, String>,
    pub call_members: HashMap<String, Vec<CallMemberEntry>>,
    pub space_children: HashMap<String, Option<String>>,
    pub my_power: i64,
    pub levels: Value,
    pub creators: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct HistoryPage {
    pub end: Option<String>,
    pub items: Vec<TimelineItem>,
    pub names: HashMap<String, String>,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn valid_id(id: &str, prefix: char) -> bool {
    !id.is_empty()
        && id.len() <= 255
        && id.starts_with(prefix)
        && !id.chars().any(|c| c.is_control() || c.is_whitespace())
        && !id.contains('/')
        && !id.contains('\\')
        && !id.contains('?')
        && !id.contains('#')
}

pub fn room_path(room: &str) -> Result<String, String> {
    if !valid_id(room, '!') {
        return Err("Canal Matrix inválido.".into());
    }
    Ok(urlencoding::encode(room).into_owned())
}

pub fn event_path(event_id: &str) -> Result<String, String> {
    if !valid_id(event_id, '$') {
        return Err("Evento Matrix inválido.".into());
    }
    Ok(urlencoding::encode(event_id).into_owned())
}

pub fn user_valid(user: &str) -> bool {
    valid_id(user, '@') && user.matches(':').count() == 1
}

pub fn mxc_parts(mxc: &str) -> Option<(String, String)> {
    let rest = mxc.strip_prefix("mxc://")?;
    let (server, media_id) = rest.split_once('/')?;
    if server.is_empty()
        || media_id.is_empty()
        || server.contains("..")
        || media_id.contains("..")
        || media_id.contains('/')
        || !server
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b":.-_".contains(&b))
        || !media_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        return None;
    }
    Some((
        urlencoding::encode(server).into_owned(),
        urlencoding::encode(media_id).into_owned(),
    ))
}

pub(super) fn ensure_unencrypted_check(encrypted: bool) -> Result<(), String> {
    if encrypted {
        return Err(
            "Canais criptografados ainda não suportam envio por esta janela; use o Element."
                .into(),
        );
    }
    Ok(())
}

pub fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or(&[])
}

pub fn privileged_creators(events: &[Value]) -> Option<Vec<String>> {
    let create = events
        .iter()
        .find(|e| e["type"] == "m.room.create" && e["state_key"] == "")?;
    let version = create["content"]["room_version"].as_str().unwrap_or("1");
    let v: u32 = version.parse().ok()?;
    if v < 12 {
        return None;
    }
    let mut creators = Vec::new();
    if let Some(sender) = create["sender"].as_str().filter(|s| user_valid(s)) {
        creators.push(sender.to_string());
    }
    for extra in list(&create["content"]["additional_creators"]) {
        if let Some(user) = extra.as_str().filter(|s| user_valid(s)) {
            if !creators.iter().any(|c| c == user) {
                creators.push(user.to_string());
            }
        }
    }
    Some(creators)
}

pub fn power_levels(events: &[Value]) -> Option<Value> {
    events
        .iter()
        .find(|e| e["type"] == "m.room.power_levels" && e["state_key"] == "")
        .map(|e| e["content"].clone())
}

pub fn power_of_user(events: &[Value], user: &str) -> (i64, Value) {
    let levels = power_levels(events).unwrap_or_else(|| json!({}));
    if privileged_creators(events).is_some_and(|creators| creators.iter().any(|c| c == user)) {
        return (UNLIMITED, levels);
    }
    let level = levels["users"][user]
        .as_i64()
        .unwrap_or_else(|| levels["users_default"].as_i64().unwrap_or(0));
    (level, levels)
}

pub fn channel_name(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty()
        || name.chars().count() > 80
        || name.chars().any(char::is_control)
    {
        return Err("Use um nome de canal com até 80 caracteres.".into());
    }
    Ok(name.to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelKind {
    Text,
    Voice,
    Gallery,
}

pub fn channel_body(
    name: &str,
    kind: ChannelKind,
    community_users: &serde_json::Map<String, Value>,
    creator: &str,
    room_version: &str,
) -> Value {
    let mut users = community_users.clone();
    if room_version.parse::<u32>().ok().is_some_and(|v| v >= 12) {
        users.remove(creator);
    }
    let mut events = json!({
        "m.room.name": 50,
        "m.room.topic": 50,
        "m.room.avatar": 50,
        "m.room.power_levels": 100
    });
    if kind == ChannelKind::Voice {
        events["org.matrix.msc3401.call.member"] = json!(0);
        events["m.call.member"] = json!(0);
        events["org.matrix.msc4143.rtc.member"] = json!(0);
    }
    let mut body = json!({
        "name": name,
        "visibility": "private",
        "room_version": room_version,
        "initial_state": [
            { "type": "m.space.parent", "state_key": ROOM, "content": { "via": ["matrix.org"], "canonical": true } },
            { "type": "m.room.join_rules", "state_key": "", "content": { "join_rule": "restricted", "allow": [{ "type": "m.room_membership", "room_id": ROOM }] } }
        ],
        "power_level_content_override": {
            "users_default": 0,
            "events_default": 0,
            "state_default": 50,
            "invite": 50,
            "kick": 50,
            "ban": 50,
            "redact": 50,
            "events": events,
            "users": users
        }
    });
    let room_type = match kind {
        ChannelKind::Text => None,
        ChannelKind::Voice => Some(VOICE_ROOM_TYPE),
        ChannelKind::Gallery => Some(GALLERY_ROOM_TYPE),
    };
    if let Some(room_type) = room_type {
        body["creation_content"] = json!({ "type": room_type });
    }
    body
}

pub fn channel_creation_error(status: u16, body: &Value) -> String {
    if status == 429 {
        return "Aguarde alguns segundos antes de criar outro canal no Matrix.".into();
    }
    let code = body["errcode"]
        .as_str()
        .filter(|c| {
            !c.is_empty()
                && c.len() <= 48
                && c.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        });
    match code {
        Some(code) => format!("Não foi possível criar o canal no Matrix. (HTTP {status}, {code})"),
        None => format!("Não foi possível criar o canal no Matrix. (HTTP {status})"),
    }
}

fn strip_reply_quote(body: &str) -> String {
    if !body.starts_with("> ") {
        return body.to_string();
    }
    let mut lines = body.lines().peekable();
    let mut saw_quote = false;
    while lines.peek().is_some_and(|line| line.starts_with("> ")) {
        saw_quote = true;
        lines.next();
    }
    if !saw_quote {
        return body.to_string();
    }
    if lines.peek().is_some_and(|line| line.trim().is_empty()) {
        lines.next();
    }
    let remainder: Vec<&str> = lines.collect();
    if remainder.is_empty() {
        body.to_string()
    } else {
        remainder.join("\n")
    }
}

/// The pictures after the first one, without what is not a picture of a server.
fn more_pictures(content: &Value) -> Vec<MorePicture> {
    if content["msgtype"] != "m.image" {
        return vec![];
    }
    let picture = |one: &Value| {
        let url = one["url"].as_str().filter(|url| mxc_parts(url).is_some())?;
        let kind = match one["info"]["mimetype"].as_str()? {
            "image/gif" => MediaKind::Gif,
            mime if mime.starts_with("image/") => MediaKind::Picture,
            _ => return None,
        };
        Some(MorePicture { kind, url: url.to_owned() })
    };
    list(&content[MORE_KEY]).iter().filter_map(picture).take(POST_PICTURES - 1).collect()
}

pub fn chat_event(event: &Value) -> Option<TimelineItem> {
    if event["unsigned"]["redacted_because"].is_object() {
        return None;
    }
    let kind = event["type"].as_str()?;
    let id = event["event_id"].as_str()?.to_string();
    let sender = event["sender"].as_str().unwrap_or("").to_string();
    let ts = event["origin_server_ts"].as_i64().unwrap_or(0);
    let content = &event["content"];
    match kind {
        "m.room.redaction" => {
            let target = event["redacts"]
                .as_str()
                .or_else(|| content["redacts"].as_str())?
                .to_string();
            Some(TimelineItem::Redaction { target })
        }
        "m.reaction" => {
            let rel = &content["m.relates_to"];
            if rel["rel_type"] != "m.annotation" {
                return None;
            }
            let target = rel["event_id"].as_str()?.to_string();
            let key = rel["key"].as_str()?.to_string();
            Some(TimelineItem::Reaction {
                event_id: id,
                target,
                key,
                sender,
            })
        }
        "m.sticker" => {
            let body = content["body"].as_str().unwrap_or("Sticker").to_string();
            let url = content["url"].as_str().map(str::to_string);
            Some(TimelineItem::Message(ChatMessage {
                id,
                sender,
                ts,
                msgtype: "m.image".into(),
                body,
                edited: false,
                reply_to: None,
                url: url.clone(),
                thumbnail_url: url,
                mimetype: content["info"]["mimetype"].as_str().map(str::to_string),
                filename: None,
                size: content["info"]["size"].as_u64(),
                game: content[GAME_KEY].as_str().and_then(clean_activity),
                more: vec![],
                reactions: BTreeMap::new(),
            }))
        }
        "m.room.message" => {
            let rel = &content["m.relates_to"];
            if rel["rel_type"] == "m.replace" {
                let target = rel["event_id"].as_str()?.to_string();
                let new_body = content["m.new_content"]["body"]
                    .as_str()
                    .or_else(|| content["body"].as_str())?
                    .to_string();
                return Some(TimelineItem::Edit {
                    target,
                    body: new_body,
                });
            }
            let msgtype = content["msgtype"].as_str().unwrap_or("m.text").to_string();
            let reply_to = rel["m.in_reply_to"]["event_id"].as_str().map(str::to_string);
            let raw_body = content["body"].as_str().unwrap_or("");
            let body = if reply_to.is_some() {
                strip_reply_quote(raw_body)
            } else {
                raw_body.to_string()
            };
            let url = content["url"].as_str().map(str::to_string);
            let thumbnail_url = content["info"]["thumbnail_url"]
                .as_str()
                .map(str::to_string)
                .or_else(|| url.clone());
            Some(TimelineItem::Message(ChatMessage {
                id,
                sender,
                ts,
                msgtype,
                body,
                edited: false,
                reply_to,
                url,
                thumbnail_url,
                mimetype: content["info"]["mimetype"].as_str().map(str::to_string),
                filename: content["filename"]
                    .as_str()
                    .or_else(|| content["body"].as_str())
                    .map(str::to_string),
                size: content["info"]["size"].as_u64(),
                game: content[GAME_KEY].as_str().and_then(clean_activity),
                more: more_pictures(content),
                reactions: BTreeMap::new(),
            }))
        }
        _ => None,
    }
}

pub fn display_names(events: &[Value], out: &mut HashMap<String, String>) {
    for event in events {
        if event["type"] == "m.room.member" {
            if let (Some(user), Some(name)) = (
                event["state_key"].as_str(),
                event["content"]["displayname"].as_str(),
            ) {
                let trimmed = name.trim();
                if !trimmed.is_empty() && user_valid(user) {
                    out.insert(user.to_string(), trimmed.chars().take(64).collect());
                }
            }
        }
    }
}

pub(super) fn is_call_member_event(kind: &str) -> bool {
    matches!(
        kind,
        "org.matrix.msc3401.call.member" | "m.call.member" | "org.matrix.msc4143.rtc.member"
    )
}

pub(in crate::matrix) fn parse_call_member_event(
    event: &Value,
    now: i64,
) -> Option<(String, Vec<CallMemberEntry>)> {
    let kind = event["type"].as_str()?;
    if !is_call_member_event(kind) {
        return None;
    }
    let state_key = event["state_key"].as_str()?.to_string();
    if state_key.is_empty() {
        return None;
    }
    let content = &event["content"];
    let obj = content.as_object();
    if obj.is_none_or(|m| m.is_empty()) {
        return Some((state_key, Vec::new()));
    }
    let origin_ts = event["origin_server_ts"].as_i64().unwrap_or(now);
    let sender = event["sender"].as_str().unwrap_or("");
    let expiry_of = |item: &Value| -> i64 {
        if let Some(ts) = item["expires_ts"].as_i64() {
            ts
        } else if let Some(exp) = item["expires"].as_i64() {
            if exp > 10_000_000_000 {
                exp
            } else {
                origin_ts + exp
            }
        } else {
            now + 3_600_000
        }
    };
    let mut entries = Vec::new();
    if let Some(memberships) = content["memberships"].as_array() {
        for item in memberships {
            if item["application"] != "m.call" {
                continue;
            }
            let expires_at_ms = expiry_of(item);
            if expires_at_ms <= now {
                continue;
            }
            let user_id = item["user_id"]
                .as_str()
                .filter(|u| user_valid(u))
                .unwrap_or(sender);
            if !user_valid(user_id) {
                continue;
            }
            let device_id = item["device_id"].as_str().unwrap_or("").to_string();
            entries.push(CallMemberEntry {
                state_key: state_key.clone(),
                user_id: user_id.to_string(),
                device_id,
                expires_at_ms,
            });
        }
    } else if content["application"] == "m.call" {
        let expires_at_ms = expiry_of(content);
        if expires_at_ms > now {
            let derived_user = state_key
                .strip_prefix('_')
                .and_then(|rest| rest.rsplit_once('_'))
                .and_then(|(prefix, _)| {
                    if let Some(idx) = prefix.rfind("_m.call") {
                        Some(&prefix[..idx])
                    } else {
                        None
                    }
                });
            let user_id = content["user_id"]
                .as_str()
                .filter(|u| user_valid(u))
                .or_else(|| user_valid(sender).then_some(sender))
                .or_else(|| {
                    if user_valid(&state_key) {
                        Some(state_key.as_str())
                    } else {
                        derived_user.filter(|u| user_valid(u))
                    }
                });
            if let Some(user_id) = user_id {
                let device_id = content["device_id"].as_str().unwrap_or("").to_string();
                entries.push(CallMemberEntry {
                    state_key: state_key.clone(),
                    user_id: user_id.to_string(),
                    device_id,
                    expires_at_ms,
                });
            }
        }
    }
    Some((state_key, entries))
}

pub fn decode_presence(event: &Value) -> Option<(String, MatrixPresence, Option<String>)> {
    if event["type"] != "m.presence" {
        return None;
    }
    let user = event["sender"]
        .as_str()
        .filter(|s| user_valid(s))?
        .to_string();
    let content = &event["content"];
    let raw_presence = content["presence"].as_str().unwrap_or("offline");
    let raw_status = content["status_msg"].as_str().unwrap_or("").trim();
    let dnd_hint = raw_status.starts_with(DND_MARKER)
        || raw_status.to_ascii_lowercase().starts_with("ocupado");
    let clean_status = raw_status.trim_start_matches(DND_MARKER).trim();
    let presence = match raw_presence {
        "online" => MatrixPresence::Online,
        "unavailable" => {
            if dnd_hint {
                MatrixPresence::Dnd
            } else {
                MatrixPresence::Idle
            }
        }
        _ => MatrixPresence::Offline,
    };
    let status = (!clean_status.is_empty()).then(|| clean_status.to_string());
    Some((user, presence, status))
}

/// The name of a game as it may be shown to others, unless nothing is left of it.
pub fn clean_activity(name: &str) -> Option<String> {
    let name: String =
        name.chars().take(180).map(|c| if c.is_control() { ' ' } else { c }).collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

pub fn parse_game_activity_name(status_msg: &str) -> Option<String> {
    let clean = status_msg.trim_start_matches(DND_MARKER).trim();
    let rest = clean.strip_prefix("Jogando ")?;
    let name = rest.strip_suffix(" · PeliGames")?.trim();
    if name.is_empty() || name.chars().count() > 180 {
        return None;
    }
    Some(name.to_string())
}

pub fn display_name<'a>(user: &'a str, names: &'a HashMap<String, String>) -> &'a str {
    names.get(user).map(String::as_str).unwrap_or(user)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ids_mxc_and_presence_activity() {
        assert!(room_path("!abc:matrix.org").is_ok());
        assert!(room_path("#alias:matrix.org").is_err());
        assert!(user_valid("@alice:matrix.org"));
        assert!(!user_valid("alice"));
        assert_eq!(
            mxc_parts("mxc://matrix.org/AbCd123"),
            Some(("matrix.org".into(), "AbCd123".into()))
        );
        assert!(mxc_parts("mxc://matrix.org/../secret").is_none());
        assert_eq!(
            parse_game_activity_name("\u{200b}Jogando Hades II · PeliGames"),
            Some("Hades II".into())
        );
        assert_eq!(parse_game_activity_name("Ocupado"), None);
    }
}
