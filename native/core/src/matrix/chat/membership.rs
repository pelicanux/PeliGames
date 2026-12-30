//! What the service of the members gives to a Matrix account: the room of the members and the
//! proof that others can check. The account is confirmed by sending a word that is only worth
//! for some minutes to a room made for that; no session goes from one side to the other.
use super::{channels::join_room, models::*};
use crate::connections::{
    discord_account::matrix_premium_request,
    matrix_account::{checked, client, get, session, API},
};
use serde_json::{json, Value};

const EXCLUSIVE: &str =
    "Canal exclusivo para apoiadores do PeliGames no Discord ou membros convidados.";
const INVALID: &str = "Confirmação Matrix inválida.";

/// One confirmation at a time: the service keeps a single one for each account.
static CONFIRMING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// A member whose Matrix account the service knows.
pub(super) struct Grant {
    /// Signed for others to know that the account is of a member. Older services do not give it.
    pub proof: Option<String>,
}

pub(super) async fn confirm_membership() -> Result<Grant, String> {
    let _guard = CONFIRMING.lock().await;
    let data = session().await?;
    let answer =
        matrix_premium_request("matrix/challenge", &json!({ "user_id": data.user_id })).await?;
    if answer["granted"] == true {
        return read_grant(&answer, &data.user_id);
    }
    let (room, word) = read_challenge(&answer, &data.user_id)?;
    let path = room_path(&room)?;
    join_room(&room).await?;
    let confirmed = async {
        let url = format!(
            "{API}/_matrix/client/v3/rooms/{path}/send/m.room.message/{}",
            uuid::Uuid::new_v4().simple()
        );
        let sent = checked(
            client()?
                .put(url)
                .bearer_auth(&data.access_token)
                .json(&json!({ "msgtype": "m.text", "body": word }))
                .send()
                .await
                .map_err(|_| "Não foi possível confirmar sua conta Matrix.".to_string())?,
        )
        .await?;
        if !sent.status().is_success() {
            return Err("Não foi possível confirmar sua conta Matrix.".to_string());
        }
        let event: Value = sent.json().await.map_err(|_| INVALID.to_string())?;
        let id = event["event_id"].as_str().ok_or(INVALID)?;
        matrix_premium_request("matrix/confirm", &json!({ "event_id": id })).await
    }
    .await;
    // The room has no other use. Staying in it does no harm, so a failure is not told.
    if let Ok(http) = client() {
        for action in ["leave", "forget"] {
            let url = format!("{API}/_matrix/client/v3/rooms/{path}/{action}");
            let _ = http.post(url).bearer_auth(&data.access_token).json(&json!({})).send().await;
        }
    }
    read_grant(&confirmed?, &data.user_id)
}

/// The room and the word of a confirmation, which has to be of this account.
fn read_challenge(answer: &Value, me: &str) -> Result<(String, String), String> {
    let challenge = &answer["challenge"];
    let room = challenge["room_id"].as_str().ok_or(INVALID)?;
    if challenge["user_id"].as_str() != Some(me) || room == PREMIUM_ROOM || room == ROOM {
        return Err("A sessão Discord está vinculada a outra conta Matrix. Reconecte o Discord para trocar a conta.".into());
    }
    let word = challenge["body"]
        .as_str()
        .filter(|word| word.starts_with("PELiGAMES_VERIFY_") && word.len() < 128)
        .ok_or(INVALID)?;
    Ok((room.to_owned(), word.to_owned()))
}

fn read_grant(answer: &Value, me: &str) -> Result<Grant, String> {
    if answer["granted"] != true
        || answer["room_id"].as_str() != Some(PREMIUM_ROOM)
        || answer["user_id"].as_str() != Some(me)
    {
        return Err("A autorização premium pertence a outra sala ou conta Matrix. Reconecte o Discord em Conexões.".into());
    }
    Ok(Grant { proof: answer["member"].as_str().map(str::to_owned) })
}

/// Enters the room of the members, for who is one or was invited to it.
pub async fn premium_access() -> Result<PremiumAccess, String> {
    let refused = match confirm_membership().await {
        Ok(_) => {
            join_room(PREMIUM_ROOM).await?;
            return Ok(PremiumAccess { allowed: true, reason: None });
        }
        Err(error) => error,
    };
    let data = session().await?;
    let path = format!(
        "/_matrix/client/v3/rooms/{}/state/m.room.member/{}",
        room_path(PREMIUM_ROOM)?,
        urlencoding::encode(&data.user_id)
    );
    let member = get(&path, &data.access_token).await.ok().flatten();
    let allowed = member.is_some_and(|member| member["membership"] == "join");
    let reason = (!allowed).then(|| format!("{EXCLUSIVE} {refused}"));
    Ok(PremiumAccess { allowed, reason })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "@ana:matrix.org";

    #[test]
    fn the_confirmation_is_read_as_the_service_sends_it_and_only_for_this_account() {
        let answer = |user: &str, room: &str, word: &str| {
            json!({ "challenge": { "user_id": user, "room_id": room, "body": word } })
        };
        let word = "PELiGAMES_VERIFY_1";
        let read = read_challenge(&answer(ME, "!proof:matrix.org", word), ME);
        assert_eq!(read, Ok(("!proof:matrix.org".into(), word.into())));
        for wrong in [
            answer("@bia:matrix.org", "!proof:matrix.org", word),
            answer(ME, PREMIUM_ROOM, word),
            answer(ME, "!proof:matrix.org", "olá"),
            json!({ "code": word }),
        ] {
            assert!(read_challenge(&wrong, ME).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_grant_is_of_this_account_and_may_have_no_proof() {
        let answer = json!({ "granted": true, "room_id": PREMIUM_ROOM, "user_id": ME });
        assert_eq!(read_grant(&answer, ME).unwrap().proof, None);
        assert!(read_grant(&answer, "@bia:matrix.org").is_err());
    }
}
