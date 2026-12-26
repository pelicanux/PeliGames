//! End-to-end encrypted LiveKit media key validation, HKDF provider setup, and rotation.
use livekit::e2ee::key_provider::{KeyDerivationAlgorithm, KeyProvider, KeyProviderOptions};
use livekit::Room;
use serde::Deserialize;

#[derive(Clone, Deserialize)]
pub struct MediaKey {
    pub identity: String,
    pub index: i32,
    pub key: Vec<u8>,
}

pub(super) struct SecureMedia {
    pub provider: KeyProvider,
    pub keys: std::sync::mpsc::Receiver<MediaKey>,
    pub local_key: MediaKey,
}

fn key_provider() -> KeyProvider {
    KeyProvider::new(KeyProviderOptions {
        key_derivation_algorithm: KeyDerivationAlgorithm::HKDF,
        ratchet_window_size: 10,
        key_ring_size: 256,
        ..Default::default()
    })
}

pub(super) fn valid_key(key: &MediaKey) -> bool {
    !key.identity.is_empty()
        && key.identity.len() <= 512
        && (0..256).contains(&key.index)
        && matches!(key.key.len(), 16 | 32)
}

pub(super) fn prepare_secure_media(
    own: Option<MediaKey>,
    keys: Vec<MediaKey>,
) -> (Option<std::sync::mpsc::SyncSender<MediaKey>>, Option<SecureMedia>) {
    match own {
        Some(own) => {
            let provider = key_provider();
            for key in keys {
                provider.set_key(&key.identity.into(), key.index, key.key);
            }
            provider.set_key(&own.identity.clone().into(), own.index, own.key.clone());
            let (key_tx, key_rx) = std::sync::mpsc::sync_channel(512);
            (
                Some(key_tx),
                Some(SecureMedia {
                    provider,
                    keys: key_rx,
                    local_key: own,
                }),
            )
        }
        None => (None, None),
    }
}

pub(super) fn apply_pending_keys(secure: &mut SecureMedia, room: &Room) {
    while let Ok(key) = secure.keys.try_recv() {
        if key.identity == secure.local_key.identity {
            secure.local_key = key.clone();
        }
        secure
            .provider
            .set_key(&key.identity.clone().into(), key.index, key.key);
        let own = &secure.local_key;
        secure
            .provider
            .set_key(&own.identity.clone().into(), own.index, own.key.clone());
        if key.identity == own.identity {
            for ((identity, _), cryptor) in room.e2ee_manager().frame_cryptors() {
                if identity.to_string() == key.identity {
                    cryptor.set_key_index(key.index);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_key_validation_rejects_invalid_indices_and_material() {
        assert!(valid_key(&MediaKey {
            identity: "a".into(),
            index: 255,
            key: vec![1; 16]
        }));
        assert!(!valid_key(&MediaKey {
            identity: "a".into(),
            index: 256,
            key: vec![1; 16]
        }));
        assert!(!valid_key(&MediaKey {
            identity: "a".into(),
            index: 0,
            key: vec![1; 15]
        }));
    }
}
