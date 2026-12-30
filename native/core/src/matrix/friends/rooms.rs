//! Asks for, and ends, a friendship on the server. Accepting one is joining its room.
use super::ROOM_TYPE;
use crate::{
    connections::matrix_account::{API, checked, client, get, session},
    matrix::chat::{room_path, user_valid},
};
use serde_json::{Value, json};

fn invitation(user: &str) -> Value {
    json!({
        // Both can do the same in the room, which a call needs.
        "preset": "trusted_private_chat",
        "visibility": "private",
        "is_direct": true,
        "invite": [user],
        "creation_content": { "type": ROOM_TYPE }
    })
}

/// Invites `user` to be a friend and returns the room of the friendship.
pub async fn add_friend(user: &str) -> Result<String, String> {
    let user = user.trim();
    if !user_valid(user) {
        return Err("Use a conta Matrix completa, como @nome:matrix.org.".into());
    }
    let data = session().await?;
    if user == data.user_id {
        return Err("Essa é a sua própria conta.".into());
    }
    let profile = format!("/_matrix/client/v3/profile/{}", urlencoding::encode(user));
    if get(&profile, &data.access_token).await?.is_none() {
        return Err(format!("A conta {user} não foi encontrada no Matrix."));
    }
    let response = checked(
        client()?
            .post(format!("{API}/_matrix/client/v3/createRoom"))
            .bearer_auth(&data.access_token)
            .json(&invitation(user))
            .send()
            .await
            .map_err(|_| "Não foi possível conectar ao Matrix.".to_string())?,
    )
    .await?;
    let status = response.status().as_u16();
    if status == 429 {
        return Err("O Matrix pediu para esperar um pouco antes de outro convite.".into());
    }
    if !(200..300).contains(&status) {
        return Err(format!("O Matrix recusou o convite para conversar (HTTP {status})."));
    }
    let room = response.json::<Value>().await.unwrap_or_default();
    room["room_id"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "O Matrix não confirmou o convite para conversar.".into())
}

/// Leaves the room of a friendship: declines it, gives up the invitation or ends it.
pub async fn leave_friend(room: &str) -> Result<(), String> {
    let data = session().await?;
    let path = room_path(room)?;
    let post = |action: &str| {
        let url = format!("{API}/_matrix/client/v3/rooms/{path}/{action}");
        let token = data.access_token.clone();
        async move {
            let request = client()?.post(url).bearer_auth(token).json(&json!({}));
            let sent = request.send().await;
            checked(sent.map_err(|_| "Não foi possível conectar ao Matrix.".to_string())?).await
        }
    };
    let response = post("leave").await?;
    if !response.status().is_success() {
        return Err(format!(
            "O Matrix recusou desfazer a amizade (HTTP {}).",
            response.status().as_u16()
        ));
    }
    // The empty room would only take space in the account.
    let _ = post("forget").await;
    Ok(())
}
