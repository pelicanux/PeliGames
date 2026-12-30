//! The pictures of the people. The last ones that came are kept in this computer, to be seen at
//! once, and only come again when they were changed.
use super::{media::fetch_media, models::user_valid};
use crate::connections::matrix_account::{get, session};
use std::{fs, io, path::Path};

const SIDE: u32 = 96;
const LARGEST: usize = 1024 * 1024;
/// A name of a file has room for this and for what the system puts after it.
const LETTERS: usize = 200;

/// What the server says about the picture that is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AvatarNews {
    Same,
    New(Vec<u8>),
    /// The person has no picture.
    Gone,
}

struct Kept {
    mxc: String,
    picture: Vec<u8>,
}

/// The name says whose it is, for who looks in the folder.
fn file(folder: &Path, user: &str) -> std::path::PathBuf {
    let plain = |c: char| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' };
    let name: String = user.trim_start_matches('@').chars().map(plain).take(LETTERS).collect();
    folder.join(format!("{name}.avatar"))
}

/// The file begins with a line that says whose picture it is and a line with where it came from.
fn read(folder: &Path, user: &str) -> Option<Kept> {
    let bytes = fs::read(file(folder, user)).ok()?;
    let mut parts = bytes.splitn(3, |byte| *byte == b'\n');
    let mut line = || parts.next().and_then(|line| std::str::from_utf8(line).ok());
    let (of, mxc) = (line()?, line()?.to_owned());
    let same = of == user;
    let picture = parts.next()?.to_vec();
    (same && !picture.is_empty()).then_some(Kept { mxc, picture })
}

fn keep(folder: &Path, user: &str, mxc: &str, picture: &[u8]) -> Result<(), String> {
    let bytes = [user.as_bytes(), b"\n", mxc.as_bytes(), b"\n", picture].concat();
    peligames_mod_config::write_atomic_bytes(&file(folder, user), &bytes, 0o600)
}

/// The picture of `user` as it was the last time.
pub fn kept_avatar(folder: &Path, user: &str) -> Option<Vec<u8>> {
    read(folder, user).map(|kept| kept.picture)
}

/// Forgets everyone, for an account that leaves this computer.
pub fn forget_avatars(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Asks the server whether the picture of `user` is still the one that is kept.
pub async fn refresh_avatar(folder: &Path, user: &str) -> Result<AvatarNews, String> {
    if !user_valid(user) {
        return Ok(AvatarNews::Same);
    }
    let data = session().await?;
    let path = format!("/_matrix/client/v3/profile/{}", urlencoding::encode(user));
    let profile = get(&path, &data.access_token).await?.ok_or("Perfil indisponível.")?;
    let Some(mxc) = profile["avatar_url"].as_str().filter(|mxc| !mxc.is_empty()) else {
        let _ = fs::remove_file(file(folder, user));
        return Ok(AvatarNews::Gone);
    };
    if read(folder, user).is_some_and(|kept| kept.mxc == mxc) {
        return Ok(AvatarNews::Same);
    }
    let received = fetch_media(mxc, Some((SIDE, SIDE)), LARGEST).await?;
    let (_, picture) = received.ok_or("Foto indisponível.")?;
    // Without a place to be kept, it is still seen.
    let _ = keep(folder, user, mxc, &picture);
    Ok(AvatarNews::New(picture))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_kept_for_its_person_and_forgotten_with_the_account() {
        let folder =
            std::env::temp_dir().join(format!("peligames-avatars-{}", uuid::Uuid::new_v4()));
        let ana = "@ana:example.org";
        assert_eq!(kept_avatar(&folder, ana), None);
        let picture = b"\x89PNG\n\x00\n\xff";
        keep(&folder, ana, "mxc://example.org/a", picture).unwrap();
        assert!(folder.join("ana_example.org.avatar").is_file());
        assert_eq!(kept_avatar(&folder, ana).as_deref(), Some(&picture[..]));
        assert_eq!(read(&folder, ana).unwrap().mxc, "mxc://example.org/a");
        // It would have the same name of file.
        assert_eq!(kept_avatar(&folder, "@ana_example.org"), None);
        forget_avatars(&folder).unwrap();
        assert_eq!(kept_avatar(&folder, ana), None);
        forget_avatars(&folder).unwrap();
    }
}
