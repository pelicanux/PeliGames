//! Same signed P-256 lease checks as discordBenefits.ts; account flags alone never unlock features.
use super::discord_account::Status;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
#[derive(Deserialize)]
struct Key {
    kty: String,
    crv: String,
    x: String,
    y: String,
}
#[derive(Deserialize)]
pub struct Claims {
    pub sub: String,
    pub sid: String,
    pub aud: String,
    pub guild: String,
    pub benefit: String,
    #[serde(default)]
    pub dock_customization: bool,
    pub iat: u64,
    pub exp: u64,
}
pub fn verify(status: &Status, now: u64) -> Option<Claims> {
    let account = status.account.as_ref()?;
    if status.pending {
        return None;
    }
    let sid = status.session_id.as_ref()?;
    let token = status.entitlement.as_ref()?;
    if token.len() > 4096 {
        return None;
    }
    let mut parts = token.split('.');
    let payload = parts.next()?;
    let signature = URL_SAFE_NO_PAD.decode(parts.next()?).ok()?;
    if parts.next().is_some() {
        return None;
    }
    let key: Key = serde_json::from_str(include_str!(
        "../../../../src/theme/discordEntitlementKey.json"
    ))
    .ok()?;
    if key.kty != "EC" || key.crv != "P-256" {
        return None;
    }
    let mut public = vec![4];
    let x = URL_SAFE_NO_PAD.decode(key.x).ok()?;
    let y = URL_SAFE_NO_PAD.decode(key.y).ok()?;
    if x.len() != 32 || y.len() != 32 {
        return None;
    }
    public.extend(x);
    public.extend(y);
    ring::signature::UnparsedPublicKey::new(&ring::signature::ECDSA_P256_SHA256_FIXED, public)
        .verify(payload.as_bytes(), &signature)
        .ok()?;
    let c: Claims = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).ok()?).ok()?;
    if c.sub != account.id
        || c.sid != *sid
        || c.aud != "peligames-cover-effects"
        || c.guild != "1088170837921779812"
        || !matches!(c.benefit.as_str(), "youtube" | "booster" | "owner")
        || c.iat > now.saturating_add(60000)
        || c.exp <= now
        || c.exp <= c.iat
        || c.exp - c.iat > 7 * 86400000
    {
        return None;
    }
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn account_role_flags_without_a_valid_signed_lease_never_unlock_benefits() {
        let mut status = Status {
            configured: true,
            pending: false,
            offline: false,
            account: Some(super::super::discord_account::Account {
                id: "user".into(),
                name: "Name".into(),
                in_server: true,
                benefit: Some("owner".into()),
                valid_until: Some(u64::MAX),
            }),
            session_id: Some("session".into()),
            entitlement: None,
        };
        assert!(verify(&status, 1).is_none());
        status.entitlement = Some(format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(br#"{"sub":"user","benefit":"owner"}"#),
            URL_SAFE_NO_PAD.encode([0u8; 64])
        ));
        assert!(verify(&status, 1).is_none());
    }
}
