//! How a member of the project appears to others: the look that the person chose and the proof of
//! the service, in a field of the Matrix profile. Without a proof that is worth now, and of that
//! same account, the look is ignored.
use super::{membership::confirm_membership, models::*};
use crate::connections::{
    benefits::{lease_is_open, read_signed},
    matrix_account::{checked, client, get, session, API},
};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const FIELD: &str = "io.github.pelicanux.peligames.card";
const AUDIENCE: &str = "peligames-member-card";
/// A proof with less than this left is asked for again.
const RENEW: u64 = 3 * 86_400_000;

// What a newer launcher adds is read by this one as the last of each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NameStyle {
    Fade,
    Gold,
    Neon,
    Pixel,
    Rainbow,
    #[default]
    #[serde(other)]
    Plain,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Frame {
    Ring,
    Coin,
    Neon,
    Pixel,
    #[default]
    #[serde(other)]
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Backdrop {
    Night,
    Arcade,
    Tube,
    Valley,
    #[default]
    #[serde(other)]
    None,
}

impl NameStyle {
    pub const ALL: [Self; 6] =
        [Self::Plain, Self::Fade, Self::Gold, Self::Neon, Self::Pixel, Self::Rainbow];

    /// The same word that is kept.
    pub fn key(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Fade => "fade",
            Self::Gold => "gold",
            Self::Neon => "neon",
            Self::Pixel => "pixel",
            Self::Rainbow => "rainbow",
        }
    }
}

impl Frame {
    pub const ALL: [Self; 5] = [Self::None, Self::Ring, Self::Coin, Self::Neon, Self::Pixel];

    /// The same word that is kept.
    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Ring => "ring",
            Self::Coin => "coin",
            Self::Neon => "neon",
            Self::Pixel => "pixel",
        }
    }
}

impl Backdrop {
    pub const ALL: [Self; 5] = [Self::None, Self::Night, Self::Arcade, Self::Tube, Self::Valley];

    /// The same word that is kept.
    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Night => "night",
            Self::Arcade => "arcade",
            Self::Tube => "tube",
            Self::Valley => "valley",
        }
    }
}

/// What the person chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardStyle {
    pub name: NameStyle,
    pub frame: Frame,
    pub backdrop: Backdrop,
    pub seal: bool,
}

impl Default for CardStyle {
    fn default() -> Self {
        Self {
            name: NameStyle::Plain,
            frame: Frame::None,
            backdrop: Backdrop::None,
            seal: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MemberKind {
    Creator,
    #[default]
    #[serde(other)]
    Member,
}

/// What the time as a member gives, from the first to the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cartridge {
    Gray,
    Blue,
    Red,
    Silver,
    Gold,
    Holographic,
}

impl Cartridge {
    pub const ALL: [Self; 6] =
        [Self::Gray, Self::Blue, Self::Red, Self::Silver, Self::Gold, Self::Holographic];

    /// The days it asks for, which are the same ones in the service.
    pub fn days(self) -> u32 {
        match self {
            Self::Gray => 30,
            Self::Blue => 90,
            Self::Red => 180,
            Self::Silver => 365,
            Self::Gold => 730,
            Self::Holographic => 1095,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Gray => "gray",
            Self::Blue => "blue",
            Self::Red => "red",
            Self::Silver => "silver",
            Self::Gold => "gold",
            Self::Holographic => "holographic",
        }
    }

    pub fn after(days: u32) -> Option<Self> {
        Self::ALL.into_iter().rfind(|cartridge| days >= cartridge.days())
    }

    /// The one of a level of the service, where none is zero. A newer one is read as the last.
    fn of_level(level: u32) -> Option<Self> {
        let index = (level as usize).min(Self::ALL.len()).checked_sub(1)?;
        Some(Self::ALL[index])
    }
}

/// The look of a member that is really one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemberCard {
    pub style: CardStyle,
    pub kind: MemberKind,
    pub cartridge: Option<Cartridge>,
    pub until_ms: u64,
}

#[derive(Deserialize)]
struct Proof {
    aud: String,
    user: String,
    #[serde(default)]
    kind: MemberKind,
    #[serde(default)]
    level: u32,
    iat: u64,
    exp: u64,
}

fn read_proof(token: &str, user: &str, now: u64) -> Option<Proof> {
    let proof: Proof = read_signed(token)?;
    let fits = proof.aud == AUDIENCE && proof.user == user;
    (fits && lease_is_open(proof.iat, proof.exp, now)).then_some(proof)
}

fn read_style(field: &Value) -> Option<CardStyle> {
    serde_json::from_value(field["style"].clone()).ok()
}

fn read_card(profile: &Value, user: &str, now: u64) -> Option<MemberCard> {
    let field = &profile[FIELD];
    let proof = read_proof(field["proof"].as_str()?, user, now)?;
    let style = read_style(field)?;
    let cartridge = Cartridge::of_level(proof.level);
    Some(MemberCard { style, kind: proof.kind, cartridge, until_ms: proof.exp })
}

fn now() -> u64 {
    now_ms().max(0) as u64
}

async fn profile(user: &str, token: &str) -> Result<Value, String> {
    let path = format!("/_matrix/client/v3/profile/{}", urlencoding::encode(user));
    Ok(get(&path, token).await?.unwrap_or_default())
}

pub async fn fetch_member_card(user: &str) -> Result<Option<MemberCard>, String> {
    if !user_valid(user) {
        return Ok(None);
    }
    let data = session().await?;
    Ok(read_card(&profile(user, &data.access_token).await?, user, now()))
}

/// Shows the look to everyone, asking for a new proof only when the one that is there is ending.
/// Returns whether others can see it: a service that gives no proofs yet leaves it only here.
pub async fn publish_member_card(style: CardStyle) -> Result<bool, String> {
    let data = session().await?;
    let known = profile(&data.user_id, &data.access_token).await?;
    let known = &known[FIELD];
    let kept = known["proof"].as_str().filter(|proof| {
        read_proof(proof, &data.user_id, now()).is_some_and(|proof| proof.exp > now() + RENEW)
    });
    if kept.is_some() && read_style(known) == Some(style) {
        return Ok(true);
    }
    let proof = match kept {
        Some(proof) => proof.to_owned(),
        None => match confirm_membership().await?.proof {
            Some(proof) if read_proof(&proof, &data.user_id, now()).is_some() => proof,
            Some(_) => return Err("O comprovante de membro veio inválido.".into()),
            None => return Ok(false),
        },
    };
    let url = format!(
        "{API}/_matrix/client/v3/profile/{}/{FIELD}",
        urlencoding::encode(&data.user_id)
    );
    let response = checked(
        client()?
            .put(url)
            .bearer_auth(&data.access_token)
            .json(&json!({ FIELD: { "style": style, "proof": proof } }))
            .send()
            .await
            .map_err(|_| "Não foi possível enviar seu cartão.".to_string())?,
    )
    .await?;
    match response.status() {
        status if status.is_success() => Ok(true),
        StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED => {
            Err("O servidor Matrix da sua conta não guarda o cartão.".into())
        }
        status => Err(format!("O Matrix recusou seu cartão (HTTP {}).", status.as_u16())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_without_a_proof_of_the_service_is_ignored() {
        let field = |proof: Value| json!({ FIELD: { "style": { "name": "gold" }, "proof": proof } });
        let forged = "eyJhdWQiOiJwZWxpZ2FtZXMtbWVtYmVyLWNhcmQifQ.AAAA";
        for profile in [json!({}), field(Value::Null), field(json!(forged))] {
            assert_eq!(read_card(&profile, "@ana:matrix.org", 1), None, "{profile}");
        }
    }

    #[test]
    fn the_time_as_a_member_gives_a_cartridge() {
        for (days, expected) in [
            (0, None),
            (29, None),
            (30, Some(Cartridge::Gray)),
            (364, Some(Cartridge::Red)),
            (365, Some(Cartridge::Silver)),
            (9000, Some(Cartridge::Holographic)),
        ] {
            assert_eq!(Cartridge::after(days), expected, "{days}");
        }
        let levels = [0, 1, 6, 9].map(Cartridge::of_level);
        let last = Some(Cartridge::Holographic);
        assert_eq!(levels, [None, Some(Cartridge::Gray), last, last]);
    }

    #[test]
    fn what_a_newer_launcher_adds_is_read_as_plain() {
        let style = read_style(&json!({
            "style": { "name": "hologram", "frame": "coin", "backdrop": "ocean", "sound": 1 }
        }));
        let expected = CardStyle { frame: Frame::Coin, ..Default::default() };
        assert_eq!(style, Some(expected));
        for name in NameStyle::ALL {
            let kept = serde_json::to_value(name).unwrap();
            assert_eq!(kept, name.key());
            assert_eq!(serde_json::from_value::<NameStyle>(kept).unwrap(), name);
        }
    }
}
