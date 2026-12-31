//! How a member of the project appears to others: the look that the person chose and the proof of
//! the service, in a field of the Matrix profile. Without a proof that is worth now, and of that
//! same account, the look is ignored.
use super::{membership::confirm_membership, models::*};
use crate::connections::{
    benefits::{lease_is_open, read_signed},
    matrix_account::{API, checked, client, get, session},
};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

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
    Orbit,
    BlackHole,
    Psychedelic,
    Aura,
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
    Orbit,
    BlackHole,
    Psychedelic,
    Aura,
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
    pub const ALL: [Self; 9] = [
        Self::None,
        Self::Ring,
        Self::Coin,
        Self::Neon,
        Self::Pixel,
        Self::Orbit,
        Self::BlackHole,
        Self::Psychedelic,
        Self::Aura,
    ];

    /// The same word that is kept.
    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Ring => "ring",
            Self::Coin => "coin",
            Self::Neon => "neon",
            Self::Pixel => "pixel",
            Self::Orbit => "orbit",
            Self::BlackHole => "black-hole",
            Self::Psychedelic => "psychedelic",
            Self::Aura => "aura",
        }
    }
}

impl Backdrop {
    pub const ALL: [Self; 9] = [
        Self::None,
        Self::Night,
        Self::Arcade,
        Self::Tube,
        Self::Valley,
        Self::Orbit,
        Self::BlackHole,
        Self::Psychedelic,
        Self::Aura,
    ];

    /// The same word that is kept.
    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Night => "night",
            Self::Arcade => "arcade",
            Self::Tube => "tube",
            Self::Valley => "valley",
            Self::Orbit => "orbit",
            Self::BlackHole => "black-hole",
            Self::Psychedelic => "psychedelic",
            Self::Aura => "aura",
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
        Self { name: NameStyle::Plain, frame: Frame::None, backdrop: Backdrop::None, seal: true }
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

/// What a member gets: one for the time boosting the server, or one for the level in the channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cartridge(usize);

/// The ones of time, from the first to the last, with the days that each asks for. The service has
/// the same ones.
const TIMES: [(&str, u32); 14] = [
    ("new", 0),
    ("1-month", 30),
    ("2-months", 60),
    ("6-months", 180),
    ("1-year", 365),
    ("2-years", 730),
    ("3-years", 1095),
    ("4-years", 1460),
    ("5-years", 1825),
    ("6-years", 2190),
    ("7-years", 2555),
    ("8-years", 2920),
    ("9-years", 3285),
    ("10-years", 3650),
];
/// The ones of the levels of the channel, which come after them.
const LEVELS: [&str; 3] = ["channel-1", "channel-2", "channel-3"];

impl Cartridge {
    pub const COUNT: usize = TIMES.len() + LEVELS.len();
    /// The last one of time.
    pub const OLDEST: Self = Self(TIMES.len() - 1);

    pub fn times() -> impl Iterator<Item = Self> {
        (0..TIMES.len()).map(Self)
    }

    pub fn levels() -> impl Iterator<Item = Self> {
        (TIMES.len()..Self::COUNT).map(Self)
    }

    /// Its place among all, from zero.
    pub fn index(self) -> usize {
        self.0
    }

    /// The days that it asks for, when it is one of time.
    pub fn days(self) -> Option<u32> {
        TIMES.get(self.0).map(|(_, days)| *days)
    }

    /// The level in the channel, from one, when it is one of them.
    pub fn level(self) -> Option<usize> {
        (self.0 + 1).checked_sub(TIMES.len()).filter(|level| *level > 0)
    }

    pub fn key(self) -> &'static str {
        TIMES.get(self.0).map_or_else(|| LEVELS[self.0 - TIMES.len()], |(key, _)| key)
    }

    /// The one of who has boosted the server for `days`.
    pub fn after(days: u32) -> Self {
        Self(TIMES.iter().filter(|(_, least)| *least <= days).count() - 1)
    }

    /// The one of a level in the channel, from one.
    pub fn of_channel(level: u32) -> Option<Self> {
        Self::levels().nth((level as usize).checked_sub(1)?)
    }

    /// Whether who has this one has already passed by `other`.
    pub fn includes(self, other: Self) -> bool {
        self.level().is_some() == other.level().is_some() && self.0 >= other.0
    }

    /// The one that the service tells by its place, from one. Zero is when it does not know.
    fn at_place(place: u32) -> Option<Self> {
        (place as usize).checked_sub(1).filter(|index| *index < Self::COUNT).map(Self)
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
    let cartridge = Cartridge::at_place(proof.level);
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
    let url =
        format!("{API}/_matrix/client/v3/profile/{}/{FIELD}", urlencoding::encode(&data.user_id));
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
        let field =
            |proof: Value| json!({ FIELD: { "style": { "name": "gold" }, "proof": proof } });
        let forged = "eyJhdWQiOiJwZWxpZ2FtZXMtbWVtYmVyLWNhcmQifQ.AAAA";
        for profile in [json!({}), field(Value::Null), field(json!(forged))] {
            assert_eq!(read_card(&profile, "@ana:matrix.org", 1), None, "{profile}");
        }
    }

    #[test]
    fn the_time_or_the_level_gives_a_cartridge() {
        for (days, expected) in [
            (0, "new"),
            (29, "new"),
            (30, "1-month"),
            (364, "6-months"),
            (365, "1-year"),
            (9000, "10-years"),
        ] {
            assert_eq!(Cartridge::after(days).key(), expected, "{days}");
        }
        assert!(Cartridge::times().is_sorted_by_key(Cartridge::days));
        let of = |level| Cartridge::of_channel(level).map(Cartridge::key);
        assert_eq!([0, 1, 3, 4].map(of), [None, Some("channel-1"), Some("channel-3"), None]);
        // Zero is when it is not known, and one of a newer launcher is not known here.
        let places = [0, 1, 14, 15, 17, 18].map(|at| Cartridge::at_place(at).map(Cartridge::key));
        let expected = ["new", "10-years", "channel-1", "channel-3"].map(Some);
        assert_eq!(places[1..5], expected);
        assert_eq!([places[0], places[5]], [None, None]);
    }

    #[test]
    fn a_cartridge_only_includes_the_ones_before_it_of_the_same_kind() {
        let [first, second] = [1, 2].map(|level| Cartridge::of_channel(level).unwrap());
        assert!(second.includes(first) && second.includes(second) && !first.includes(second));
        assert!(!first.includes(Cartridge::after(0)) && !Cartridge::OLDEST.includes(first));
        assert_eq!([first.level(), second.level()], [Some(1), Some(2)]);
        assert_eq!([Cartridge::OLDEST.level(), first.days().map(|_| 0)], [None, None]);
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
        for frame in Frame::ALL {
            assert_eq!(serde_json::to_value(frame).unwrap(), frame.key());
        }
        for backdrop in Backdrop::ALL {
            assert_eq!(serde_json::to_value(backdrop).unwrap(), backdrop.key());
        }
    }
}
