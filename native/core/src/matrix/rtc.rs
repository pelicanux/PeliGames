//! MatrixRTC room signaling and LiveKit JWT authorization against Matrix.org's
//! announced LiveKit focus (`https://livekit-jwt.call.matrix.org`).
use super::chat::{now_ms, room_path};
use crate::connections::matrix_account::{checked, client, session, Session, API};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

pub const SERVICE: &str = "https://livekit-jwt.call.matrix.org";
pub const MEMBERSHIP_TTL_MS: i64 = 90_000;
pub const MEMBERSHIP_HEARTBEAT_SECS: u64 = 60;
const DELAY_RESTART_SECS: u64 = 25;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RtcIdentity {
    pub user_id: String,
    pub device_id: String,
}

impl RtcIdentity {
    pub fn call_identity(&self) -> String {
        format!("{}:{}", self.user_id, self.device_id)
    }

    pub fn call_state_key(&self) -> String {
        self.call_state_key_for_version(None)
    }

    pub fn call_state_key_for_version(&self, room_version: Option<&str>) -> String {
        let base = format!("{}_{}_m.call", self.user_id, self.device_id);
        let omit_prefix = room_version.is_some_and(|v| {
            v.starts_with("org.matrix.msc3757") || v.starts_with("org.matrix.msc3779")
        });
        if omit_prefix {
            base
        } else {
            format!("_{base}")
        }
    }
}

/// Builds a legacy MSC3401 `org.matrix.msc3401.call.member` event content matching
/// `matrix-js-sdk` `MembershipManager.makeMyMembership` so Element / old PeliGames clients recognize us.
pub fn call_membership_body(
    identity: &RtcIdentity,
    expires_ms: i64,
    created_ts: Option<i64>,
) -> Value {
    let mut body = json!({
        "application": "m.call",
        "call_id": "",
        "scope": "m.room",
        "device_id": identity.device_id,
        "membershipID": identity.call_identity(),
        "m.call.intent": "audio",
        "expires": expires_ms,
        "focus_active": {
            "type": "livekit",
            "focus_selection": "multi_sfu"
        },
        "foci_preferred": [{
            "type": "livekit",
            "livekit_service_url": SERVICE
        }]
    });
    if let Some(ts) = created_ts {
        body["created_ts"] = json!(ts);
    }
    body
}

/// Who a token is of never changes, so the server is asked only once.
static IDENTITY: tokio::sync::Mutex<Option<(String, RtcIdentity)>> =
    tokio::sync::Mutex::const_new(None);

pub async fn identity_for(token: &str) -> Result<RtcIdentity, String> {
    let mut known = IDENTITY.lock().await;
    if let Some((_, identity)) = known.as_ref().filter(|(of, _)| of == token) {
        return Ok(identity.clone());
    }
    let identity = ask_identity(token).await?;
    *known = Some((token.to_owned(), identity.clone()));
    Ok(identity)
}

async fn ask_identity(token: &str) -> Result<RtcIdentity, String> {
    let response = checked(
        client()?
            .get(format!("{API}/_matrix/client/v3/account/whoami"))
            .bearer_auth(token)
            .send()
            .await
            .map_err(|_| "Não foi possível consultar a sessão Matrix.".to_string())?,
    )
    .await?;
    if !response.status().is_success() {
        return Err(format!(
            "Não foi possível consultar a sessão Matrix (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let val: Value = response
        .json()
        .await
        .map_err(|_| "Sessão Matrix inválida.".to_string())?;
    let user_id = val["user_id"]
        .as_str()
        .ok_or("Conta Matrix inválida.")?
        .to_string();
    let device_id = val["device_id"]
        .as_str()
        .ok_or("Dispositivo Matrix indisponível.")?
        .to_string();
    Ok(RtcIdentity { user_id, device_id })
}

pub async fn current_identity() -> Result<RtcIdentity, String> {
    let account = session().await?;
    identity_for(&account.access_token).await
}

static DISCOVERY: tokio::sync::Mutex<Option<Instant>> = tokio::sync::Mutex::const_new(None);

async fn check_discovery(http: &reqwest::Client) -> Result<(), String> {
    let mut checked_at = DISCOVERY.lock().await;
    if checked_at.is_some_and(|at| at.elapsed() < Duration::from_secs(600)) {
        return Ok(());
    }
    let discovery: Value = http
        .get("https://matrix.org/.well-known/matrix/client")
        .send()
        .await
        .map_err(|_| "Descoberta de voz indisponível.")?
        .error_for_status()
        .map_err(|_| "Descoberta de voz indisponível.")?
        .json()
        .await
        .map_err(|_| "Descoberta inválida.")?;
    if !discovery["org.matrix.msc4143.rtc_foci"]
        .as_array()
        .is_some_and(|items| {
            items
                .iter()
                .any(|x| x["type"] == "livekit" && x["livekit_service_url"] == SERVICE)
        })
    {
        return Err("O serviço de voz anunciado mudou. Atualize o PeliGames.".into());
    }
    *checked_at = Some(Instant::now());
    Ok(())
}

async fn check_membership(
    http: &reqwest::Client,
    path: &str,
    account: &Session,
) -> Result<(), String> {
    let membership = http
        .get(format!(
            "{API}/_matrix/client/v3/rooms/{path}/state/m.room.member/{}",
            urlencoding::encode(&account.user_id)
        ))
        .bearer_auth(&account.access_token)
        .send()
        .await
        .map_err(|_| "Não foi possível validar a sala.")?;
    if !membership.status().is_success()
        || membership
            .json::<Value>()
            .await
            .map_err(|_| "Sala inválida.")?["membership"]
            != "join"
    {
        return Err("Entre na sala Matrix antes de conectar à voz.".into());
    }
    Ok(())
}

struct Prepared {
    room: String,
    user: String,
    at: Instant,
    credentials: (String, String),
}

static PREPARED: tokio::sync::Mutex<Option<Prepared>> = tokio::sync::Mutex::const_new(None);
static PREPARING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
const PREPARED_FOR: Duration = Duration::from_secs(60);

pub async fn prepare_credentials(room: &str) -> Result<(), String> {
    let _preparing = PREPARING.lock().await;
    let user = session().await?.user_id;
    let credentials = fetch_credentials(room).await?;
    *PREPARED.lock().await = Some(Prepared {
        room: room.to_string(),
        user,
        at: Instant::now(),
        credentials,
    });
    Ok(())
}

pub async fn credentials(room: &str) -> Result<(String, String), String> {
    let user = session().await?.user_id;
    drop(PREPARING.lock().await);
    if let Some(prepared) = PREPARED.lock().await.take() {
        if prepared.room == room && prepared.user == user && prepared.at.elapsed() < PREPARED_FOR {
            return Ok(prepared.credentials);
        }
    }
    fetch_credentials(room).await
}

/// What proves to the service of the calls who the person is.
async fn voice_authorization(http: &reqwest::Client, account: &Session) -> Result<Value, String> {
    let answer = http
        .post(format!(
            "{API}/_matrix/client/v3/user/{}/openid/request_token",
            urlencoding::encode(&account.user_id)
        ))
        .bearer_auth(&account.access_token)
        .json(&json!({}))
        .send()
        .await
        .map_err(|_| "Autorização de voz indisponível.")?
        .error_for_status()
        .map_err(|_| "O Matrix recusou a autorização de voz.")?;
    answer.json().await.map_err(|_| "Autorização inválida.".into())
}

async fn fetch_credentials(room: &str) -> Result<(String, String), String> {
    let account = session().await?;
    let path = room_path(room)?;
    let http = client()?;
    let (_, who, _, openid) = tokio::try_join!(
        check_membership(&http, &path, &account),
        identity_for(&account.access_token),
        check_discovery(&http),
        voice_authorization(&http, &account),
    )?;
    let response = http
        .post(format!("{SERVICE}/sfu/get"))
        .json(&json!({
            "room": room,
            "device_id": who.device_id,
            "openid_token": openid,
        }))
        .send()
        .await
        .map_err(|_| "O serviço de voz não respondeu.")?;
    if !response.status().is_success() {
        return Err(format!(
            "O serviço Matrix recusou a chamada (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let value: Value = response
        .json()
        .await
        .map_err(|_| "Resposta de voz inválida.")?;
    let url = value["url"].as_str().ok_or("Servidor de voz ausente.")?;
    let parsed = reqwest::Url::parse(url).map_err(|_| "Servidor de voz inválido.")?;
    if parsed.scheme() != "wss" || parsed.host_str().is_none() || !parsed.username().is_empty() {
        return Err("O serviço não forneceu conexão de voz segura.".into());
    }
    if session().await?.user_id != account.user_id {
        return Err("A conta Matrix mudou.".into());
    }
    Ok((
        url.into(),
        value["jwt"]
            .as_str()
            .ok_or("Autorização de voz ausente.")?
            .into(),
    ))
}

#[derive(Clone, Debug)]
pub struct CallMembershipSession {
    room: String,
    identity: RtcIdentity,
    state_key: String,
    /// The entry and when it was sent here, until the server says when it received it.
    event_id: String,
    sent_ms: i64,
    created_ts: Option<i64>,
    iteration: i64,
    delay_id: Option<String>,
}

/// The version that each room was created with, which never changes.
static VERSIONS: std::sync::Mutex<BTreeMap<String, String>> =
    std::sync::Mutex::new(BTreeMap::new());

async fn fetch_room_version(http: &reqwest::Client, path: &str, token: &str) -> Option<String> {
    if let Some(known) = VERSIONS.lock().ok()?.get(path) {
        return Some(known.clone());
    }
    let url = format!("{API}/_matrix/client/v3/rooms/{path}/state/m.room.create");
    let res = http.get(url).bearer_auth(token).send().await.ok()?;
    if !res.status().is_success() {
        return None;
    }
    let val: Value = res.json().await.ok()?;
    let version = val["room_version"].as_str()?.to_owned();
    VERSIONS.lock().ok()?.insert(path.to_owned(), version.clone());
    Some(version)
}

async fn fetch_event_origin_ts(
    http: &reqwest::Client,
    path: &str,
    event_id: &str,
    token: &str,
) -> Option<i64> {
    if event_id.is_empty() {
        return None;
    }
    let url = format!(
        "{API}/_matrix/client/v3/rooms/{path}/event/{}",
        urlencoding::encode(event_id)
    );
    let res = http.get(url).bearer_auth(token).send().await.ok()?;
    if !res.status().is_success() {
        return None;
    }
    let val: Value = res.json().await.ok()?;
    val["origin_server_ts"].as_i64()
}

async fn put_call_member_state(
    http: &reqwest::Client,
    path: &str,
    state_key: &str,
    token: &str,
    body: &Value,
    delay_ms: Option<i64>,
) -> Result<reqwest::Response, String> {
    let mut url = format!(
        "{API}/_matrix/client/v3/rooms/{path}/state/org.matrix.msc3401.call.member/{}",
        urlencoding::encode(state_key)
    );
    if let Some(delay) = delay_ms {
        url.push_str(&format!("?org.matrix.msc4140.delay={delay}"));
    }
    checked(
        http.put(url)
            .bearer_auth(token)
            .json(body)
            .send()
            .await
            .map_err(|_| "Não foi possível publicar sua entrada no canal de voz.".to_string())?,
    )
    .await
}

async fn schedule_delayed_leave(
    http: &reqwest::Client,
    path: &str,
    state_key: &str,
    token: &str,
) -> Option<String> {
    let mut delay = MEMBERSHIP_TTL_MS;
    for _ in 0..2 {
        let Ok(res) =
            put_call_member_state(http, path, state_key, token, &json!({}), Some(delay)).await
        else {
            return None;
        };
        if res.status().is_success() {
            let val: Value = res.json().await.ok()?;
            return val["delay_id"].as_str().map(str::to_string);
        }
        let val: Value = res.json().await.unwrap_or(Value::Null);
        if val["org.matrix.msc4140.errcode"] == "M_MAX_DELAY_EXCEEDED"
            && let Some(max_delay) = val["org.matrix.msc4140.max_delay"].as_i64()
            && max_delay > 0
            && max_delay < delay
        {
            delay = max_delay;
            continue;
        }
        return None;
    }
    None
}

async fn update_delayed_event(
    http: &reqwest::Client,
    delay_id: &str,
    token: &str,
    action: &str,
) -> Option<u16> {
    let url = format!(
        "{API}/_matrix/client/unstable/org.matrix.msc4140/delayed_events/{}/{}",
        urlencoding::encode(delay_id),
        action
    );
    let res = http.post(url).bearer_auth(token).send().await.ok()?;
    Some(res.status().as_u16())
}

impl CallMembershipSession {
    pub fn room(&self) -> &str {
        &self.room
    }

    pub fn identity(&self) -> &RtcIdentity {
        &self.identity
    }

    /// Joins MSC3401 MatrixRTC membership matching `matrix-js-sdk` (`expires: 90s`,
    /// `multi_sfu`, `m.call.intent: audio`, `membershipID`, and optional MSC4140 delayed leave).
    pub async fn join(room: &str, identity: &RtcIdentity) -> Result<Self, String> {
        let account = session().await?;
        let path = room_path(room)?;
        let http = client()?;
        let version = fetch_room_version(&http, &path, &account.access_token).await;
        let state_key = identity.call_state_key_for_version(version.as_deref());
        let token = &account.access_token;
        let body = call_membership_body(identity, MEMBERSHIP_TTL_MS, None);
        let sent_ms = now_ms();
        let (delay_id, response) = tokio::join!(
            schedule_delayed_leave(&http, &path, &state_key, token),
            put_call_member_state(&http, &path, &state_key, token, &body, None),
        );
        let response = response?;
        if !response.status().is_success() {
            return Err(format!(
                "O Matrix recusou registrar sua entrada na voz (HTTP {}).",
                response.status().as_u16()
            ));
        }
        let val: Value = response.json().await.unwrap_or(Value::Null);
        Ok(Self {
            room: room.to_string(),
            identity: identity.clone(),
            state_key,
            event_id: val["event_id"].as_str().unwrap_or_default().to_owned(),
            sent_ms,
            created_ts: None,
            iteration: 1,
            delay_id,
        })
    }

    pub async fn restart_delayed_leave(&mut self) {
        let Some(delay_id) = self.delay_id.clone() else {
            return;
        };
        let Ok(account) = session().await else {
            return;
        };
        let Ok(http) = client() else {
            return;
        };
        if matches!(
            update_delayed_event(&http, &delay_id, &account.access_token, "restart").await,
            Some(404)
        ) {
            if let Ok(path) = room_path(&self.room) {
                self.delay_id =
                    schedule_delayed_leave(&http, &path, &self.state_key, &account.access_token)
                        .await;
            }
        }
    }

    pub async fn refresh(&mut self) -> Result<(), String> {
        let account = session().await?;
        let path = room_path(&self.room)?;
        let http = client()?;
        if let Some(delay_id) = self.delay_id.clone() {
            if matches!(
                update_delayed_event(&http, &delay_id, &account.access_token, "restart").await,
                Some(404)
            ) {
                self.delay_id =
                    schedule_delayed_leave(&http, &path, &self.state_key, &account.access_token)
                        .await;
            }
        }
        if self.created_ts.is_none() {
            let token = &account.access_token;
            let received = fetch_event_origin_ts(&http, &path, &self.event_id, token).await;
            self.created_ts = Some(received.unwrap_or(self.sent_ms));
        }
        let next_iter = self.iteration + 1;
        let expires = MEMBERSHIP_TTL_MS.saturating_mul(next_iter);
        let body = call_membership_body(&self.identity, expires, self.created_ts);
        let response = put_call_member_state(
            &http,
            &path,
            &self.state_key,
            &account.access_token,
            &body,
            None,
        )
        .await?;
        if !response.status().is_success() {
            return Err(format!(
                "O Matrix recusou atualizar sua entrada na voz (HTTP {}).",
                response.status().as_u16()
            ));
        }
        self.iteration = next_iter;
        Ok(())
    }

    pub async fn leave(&mut self) -> Result<(), String> {
        let account = session().await?;
        let path = room_path(&self.room)?;
        let http = client()?;
        if let Some(delay_id) = self.delay_id.take() {
            let _ = update_delayed_event(&http, &delay_id, &account.access_token, "cancel").await;
        }
        let _ = http
            .put(format!(
                "{API}/_matrix/client/v3/rooms/{path}/state/org.matrix.msc3401.call.member/{}",
                urlencoding::encode(&self.state_key)
            ))
            .bearer_auth(&account.access_token)
            .json(&json!({}))
            .send()
            .await;
        Ok(())
    }

    pub fn delay_restart_interval() -> Duration {
        Duration::from_secs(DELAY_RESTART_SECS)
    }

    pub fn refresh_interval() -> Duration {
        Duration::from_secs(MEMBERSHIP_HEARTBEAT_SECS)
    }
}

/// Publishes (or refreshes) this device's MSC3401 MatrixRTC membership state
/// so other Element/PeliGames participants see us in the voice channel.
pub async fn publish_call_membership(room: &str, identity: &RtcIdentity) -> Result<(), String> {
    let _ = CallMembershipSession::join(room, identity).await?;
    Ok(())
}

/// Clears a specific state key of MSC3401 MatrixRTC membership (used both on leave and stale cleanup).
pub async fn clear_call_membership_state_key(room: &str, state_key: &str) -> Result<(), String> {
    let account = session().await?;
    let path = room_path(room)?;
    let http = client()?;
    let url = format!(
        "{API}/_matrix/client/v3/rooms/{path}/state/org.matrix.msc3401.call.member/{}",
        urlencoding::encode(state_key)
    );
    let _ = http
        .put(url)
        .bearer_auth(&account.access_token)
        .json(&json!({}))
        .send()
        .await;
    Ok(())
}

/// Clears this device's MatrixRTC membership state when leaving a voice channel.
pub async fn clear_call_membership(room: &str, identity: &RtcIdentity) -> Result<(), String> {
    let account = session().await?;
    let path = room_path(room)?;
    let http = client()?;
    let version = fetch_room_version(&http, &path, &account.access_token).await;
    let state_key = identity.call_state_key_for_version(version.as_deref());
    clear_call_membership_state_key(room, &state_key).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rtc_identity_formats_call_id_and_state_key() {
        let id = RtcIdentity {
            user_id: "@alice:matrix.org".into(),
            device_id: "ABC123".into(),
        };
        assert_eq!(id.call_identity(), "@alice:matrix.org:ABC123");
        assert_eq!(id.call_state_key(), "_@alice:matrix.org_ABC123_m.call");
        assert_eq!(
            id.call_state_key_for_version(Some("org.matrix.msc3757.11")),
            "@alice:matrix.org_ABC123_m.call"
        );
    }

    #[test]
    fn call_membership_body_matches_matrix_js_sdk_schema() {
        let id = RtcIdentity {
            user_id: "@alice:matrix.org".into(),
            device_id: "DEV1".into(),
        };
        let initial = call_membership_body(&id, MEMBERSHIP_TTL_MS, None);
        assert_eq!(initial["application"], "m.call");
        assert_eq!(initial["call_id"], "");
        assert_eq!(initial["scope"], "m.room");
        assert_eq!(initial["device_id"], "DEV1");
        assert_eq!(initial["membershipID"], "@alice:matrix.org:DEV1");
        assert_eq!(initial["m.call.intent"], "audio");
        assert_eq!(initial["expires"], 90_000);
        assert!(initial.get("expires_ts").is_none());
        assert!(initial.get("created_ts").is_none());
        assert_eq!(initial["focus_active"]["type"], "livekit");
        assert_eq!(initial["focus_active"]["focus_selection"], "multi_sfu");
        assert_eq!(initial["foci_preferred"][0]["type"], "livekit");
        assert_eq!(
            initial["foci_preferred"][0]["livekit_service_url"],
            SERVICE
        );
        assert!(initial["foci_preferred"][0].get("livekit_alias").is_none());

        let updated = call_membership_body(&id, MEMBERSHIP_TTL_MS * 2, Some(1_700_000_000_000));
        assert_eq!(updated["expires"], 180_000);
        assert_eq!(updated["created_ts"], 1_700_000_000_000_i64);
    }
}
