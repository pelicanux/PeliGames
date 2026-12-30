//! What the launchers of two friends tell each other: the status, the open game and an
//! invitation to a call. It goes straight to the friend and stays in no room, so it also works
//! on servers that do not share the presence of their people.
use crate::{
    connections::matrix_account::{API, checked, client, session},
    matrix::chat::{MatrixPresence, clean_activity, now_ms, user_valid, valid_id},
};
use serde_json::{Map, Value, json};

const EVENT: &str = "io.github.pelicanux.peligames.status";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Signal {
    pub presence: MatrixPresence,
    pub game: Option<String>,
    /// Whether an answer with the status of the other side is expected.
    pub ask: bool,
    /// The voice channel that the friend is invited to.
    pub call: Option<String>,
    pub sent_ms: i64,
}

impl Signal {
    fn body(&self) -> Value {
        json!({
            "presence": self.presence,
            "game": self.game,
            "ask": self.ask,
            "call": self.call,
            "sent": self.sent_ms,
        })
    }

    pub(super) fn read(event: &Value) -> Option<(String, Self)> {
        if event["type"] != EVENT {
            return None;
        }
        let sender = event["sender"].as_str().filter(|sender| user_valid(sender))?;
        let content = &event["content"];
        let signal = Self {
            presence: serde_json::from_value(content["presence"].clone()).ok()?,
            game: content["game"].as_str().and_then(clean_activity),
            ask: content["ask"] == true,
            call: content["call"].as_str().filter(|room| valid_id(room, '!')).map(str::to_owned),
            sent_ms: content["sent"].as_i64()?,
        };
        Some((sender.to_owned(), signal))
    }
}

/// Tells `users` the status, in one request.
pub async fn tell_status(users: &[String], mut signal: Signal) -> Result<(), String> {
    if users.is_empty() {
        return Ok(());
    }
    let data = session().await?;
    signal.sent_ms = now_ms();
    let body = signal.body();
    let messages: Map<_, _> =
        users.iter().map(|user| (user.clone(), json!({ "*": body.clone() }))).collect();
    let url =
        format!("{API}/_matrix/client/v3/sendToDevice/{EVENT}/{}", uuid::Uuid::new_v4().simple());
    let response = checked(
        client()?
            .put(url)
            .bearer_auth(&data.access_token)
            .json(&json!({ "messages": messages }))
            .send()
            .await
            .map_err(|_| "Não foi possível avisar seus amigos.".to_string())?,
    )
    .await?;
    if !response.status().is_success() {
        return Err(format!(
            "O Matrix recusou avisar seus amigos (HTTP {}).",
            response.status().as_u16()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_told_is_read_back_and_what_is_not_valid_is_left_out() {
        let signal = Signal {
            presence: MatrixPresence::Dnd,
            game: Some("Hades II".into()),
            ask: true,
            call: Some("!voice:matrix.org".into()),
            sent_ms: 42,
        };
        let event =
            |content: Value| json!({ "type": EVENT, "sender": "@ana:x.org", "content": content });
        assert_eq!(Signal::read(&event(signal.body())), Some(("@ana:x.org".into(), signal)));

        let odd =
            json!({ "presence": "online", "game": "\n \u{7}", "call": "#alias:x", "sent": 1 });
        let (_, read) = Signal::read(&event(odd)).unwrap();
        assert_eq!((read.game, read.call, read.ask), (None, None, false));
        assert_eq!(Signal::read(&event(json!({ "presence": "flying", "sent": 1 }))), None);
        assert_eq!(Signal::read(&json!({ "type": "m.room_key", "sender": "@ana:x.org" })), None);
    }
}
