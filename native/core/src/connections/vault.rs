//! The sign-ins of a computer without a working keyring, encrypted in the folder of the launcher.
//!
//! The key depends on this computer, so a copy of the folder is of no use elsewhere. It does not
//! protect from a program that already runs as the same person, which only a keyring can do.
use ring::{
    aead::{Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    hkdf::{HKDF_SHA256, Salt},
    rand::{SecureRandom, SystemRandom},
};
use std::{
    fs,
    io::{ErrorKind, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

const SECRET: usize = 32;
const PURPOSE: &[u8] = b"peligames sign-ins 1";

pub(super) struct Vault {
    folder: PathBuf,
    computer: Vec<u8>,
}

fn failed(_: impl Sized) -> String {
    "Não foi possível guardar o login na pasta do PeliGames.".into()
}

impl Vault {
    pub fn here() -> Result<Self, String> {
        let known = ["/etc/machine-id", "/var/lib/dbus/machine-id"];
        let computer = known.iter().find_map(|file| fs::read(file).ok()).unwrap_or_default();
        Ok(Self { folder: crate::paths::app_path("settings/accounts")?, computer })
    }

    fn file(&self, service: &str) -> PathBuf {
        self.folder.join(format!("{service}.login"))
    }

    /// What was kept for `service`. What came from another computer cannot be read and is nothing.
    pub fn read(&self, service: &str) -> Result<Option<String>, String> {
        let mut sealed = match fs::read(self.file(service)) {
            Ok(sealed) if sealed.len() > NONCE_LEN => sealed,
            Ok(_) => return Ok(None),
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err("Não foi possível ler o login da pasta do PeliGames.".into()),
        };
        let Ok(secret) = fs::read(self.secret_file()) else {
            return Ok(None);
        };
        let mut text = sealed.split_off(NONCE_LEN);
        let nonce = Nonce::try_assume_unique_for_key(&sealed).map_err(failed)?;
        let about = Aad::from(service.as_bytes());
        let opened = self.key(&secret)?.open_in_place(nonce, about, &mut text).ok();
        Ok(opened.and_then(|text| String::from_utf8(text.to_vec()).ok()))
    }

    pub fn keep(&self, service: &str, value: &str) -> Result<(), String> {
        fs::DirBuilder::new().recursive(true).mode(0o700).create(&self.folder).map_err(failed)?;
        let key = self.key(&self.secret()?)?;
        let mut nonce = [0; NONCE_LEN];
        SystemRandom::new().fill(&mut nonce).map_err(failed)?;
        let mut text = value.as_bytes().to_vec();
        let about = Aad::from(service.as_bytes());
        key.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), about, &mut text)
            .map_err(failed)?;
        let sealed = [nonce.as_slice(), &text].concat();
        peligames_mod_config::write_atomic_bytes(&self.file(service), &sealed, 0o600)
            .map_err(failed)
    }

    /// Returns whether there was something.
    pub fn forget(&self, service: &str) -> Result<bool, String> {
        match fs::remove_file(self.file(service)) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
            Err(_) => Err("Não foi possível apagar o login da pasta do PeliGames.".into()),
        }
    }

    fn secret_file(&self) -> PathBuf {
        self.folder.join("secret.key")
    }

    /// The random part of the key, made the first time.
    fn secret(&self) -> Result<Vec<u8>, String> {
        let file = self.secret_file();
        if let Some(known) = whole_secret(&file) {
            return Ok(known);
        }
        let mut secret = vec![0; SECRET];
        SystemRandom::new().fill(&mut secret).map_err(failed)?;
        let made = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&file);
        match made {
            Ok(mut made) => {
                made.write_all(&secret).and_then(|()| made.sync_all()).map_err(failed)?;
                Ok(secret)
            }
            // Another window of the launcher made it first.
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                whole_secret(&file).ok_or_else(|| failed(()))
            }
            Err(error) => Err(failed(error)),
        }
    }

    fn key(&self, secret: &[u8]) -> Result<LessSafeKey, String> {
        let mixed = Salt::new(HKDF_SHA256, &self.computer).extract(secret);
        let key = mixed.expand(&[PURPOSE], &CHACHA20_POLY1305).map_err(failed)?;
        Ok(LessSafeKey::new(UnboundKey::from(key)))
    }
}

fn whole_secret(file: &Path) -> Option<Vec<u8>> {
    fs::read(file).ok().filter(|secret| secret.len() == SECRET)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const SERVICE: &str = "matrix-community-chat";

    pub fn vault(name: &str) -> Vault {
        let folder =
            std::env::temp_dir().join(format!("peligames-vault-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        Vault { folder, computer: b"this one".to_vec() }
    }

    #[test]
    fn a_login_is_read_back_and_never_written_as_it_is() {
        let vault = vault("read");
        assert_eq!(vault.read(SERVICE), Ok(None));
        vault.keep(SERVICE, "a token").unwrap();
        vault.keep(SERVICE, "another token").unwrap();
        assert_eq!(vault.read(SERVICE).unwrap().as_deref(), Some("another token"));
        for file in fs::read_dir(&vault.folder).unwrap().flatten() {
            let bytes = fs::read(file.path()).unwrap();
            assert!(!bytes.windows(5).any(|part| part == b"token"));
            assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        }
        assert_eq!((vault.forget(SERVICE), vault.forget(SERVICE)), (Ok(true), Ok(false)));
        assert_eq!(vault.read(SERVICE), Ok(None));
        fs::remove_dir_all(&vault.folder).unwrap();
    }

    #[test]
    fn a_login_serves_only_its_account_in_its_computer() {
        let mut vault = vault("elsewhere");
        vault.keep(SERVICE, "a token").unwrap();
        fs::copy(vault.file(SERVICE), vault.file("discord-oauth-session")).unwrap();
        assert_eq!(vault.read("discord-oauth-session"), Ok(None));
        vault.computer = b"another one".to_vec();
        assert_eq!(vault.read(SERVICE), Ok(None));
        fs::remove_dir_all(&vault.folder).unwrap();
    }
}
