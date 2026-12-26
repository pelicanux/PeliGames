//! Generic local Unix socket listener for external deep-link requests targeting an add-on tab.
use std::{fs, io::Read, os::unix::net::UnixListener, path::PathBuf, sync::mpsc, time::Duration};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddonNavRequest {
    pub addon_id: String,
    pub game_directory: Option<String>,
    pub game_id: Option<String>,
    pub category: Option<String>,
}

pub enum Request {
    Navigate(AddonNavRequest),
    OpenBrowser(String),
}

pub struct NavSocketGuard(Option<PathBuf>);

impl Drop for NavSocketGuard {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = fs::remove_file(path);
        }
    }
}

pub fn socket_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(std::env::temp_dir);
    dir.join("peligames-native-nav.sock")
}

fn valid_identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub fn parse_request(bytes: &[u8]) -> Option<AddonNavRequest> {
    let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let addon_id = value.get("addon_id")?.as_str()?.trim();
    if !valid_identifier(addon_id) {
        return None;
    }

    let game_directory = match value.get("game_directory") {
        None | Some(serde_json::Value::Null) => None,
        Some(v) => {
            let raw = v.as_str()?.trim();
            if raw.is_empty()
                || raw.len() > 4096
                || raw.contains('\0')
                || !std::path::Path::new(raw).is_absolute()
            {
                return None;
            }
            Some(raw.to_string())
        }
    };

    let game_id = match value.get("game_id") {
        None | Some(serde_json::Value::Null) => None,
        Some(v) => {
            let raw = v.as_str()?.trim();
            if raw.is_empty() || raw.len() > 512 || raw.contains('\0') {
                return None;
            }
            Some(raw.to_string())
        }
    };

    let category = match value.get("category") {
        None | Some(serde_json::Value::Null) => None,
        Some(v) => {
            let raw = v.as_str()?.trim();
            if !valid_identifier(raw) {
                return None;
            }
            Some(raw.to_string())
        }
    };

    Some(AddonNavRequest {
        addon_id: addon_id.to_string(),
        game_directory,
        game_id,
        category,
    })
}

fn parse_message(bytes: &[u8]) -> Option<Request> {
    let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    if let Some(url) = value.get("external_url") {
        let url = url.as_str()?;
        // The socket handles desktop hand-offs. Only HTTPS URLs may reach the browser.
        let host = url
            .strip_prefix("https://")?
            .split(['/', '?', '#'])
            .next()?;
        if url.len() > 2048
            || url.chars().any(char::is_whitespace)
            || url.chars().any(char::is_control)
            || host.is_empty()
            || !host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
        {
            return None;
        }
        return Some(Request::OpenBrowser(url.into()));
    }
    parse_request(bytes).map(Request::Navigate)
}

pub fn start_listener() -> Option<(mpsc::Receiver<Request>, NavSocketGuard)> {
    if cfg!(test) {
        return None;
    }
    let path = socket_path();
    let _ = fs::remove_file(&path);
    let listener = UnixListener::bind(&path).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("peligames-addon-nav".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut reader = stream.take(4096);
                let mut buf = Vec::new();
                if reader.read_to_end(&mut buf).is_ok() {
                    if let Some(req) = parse_message(&buf) {
                        if tx.send(req).is_err() {
                            break;
                        }
                    }
                }
            }
        })
        .ok()?;
    Some((rx, NavSocketGuard(Some(path))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_and_rejects_malformed_requests() {
        let valid = br#"{"addon_id":"nexus","game_directory":"/games/Palworld","game_id":"id-1","category":"downloads"}"#;
        let req = parse_request(valid).expect("valid payload");
        assert_eq!(req.addon_id, "nexus");
        assert_eq!(req.game_directory.as_deref(), Some("/games/Palworld"));
        assert_eq!(req.game_id.as_deref(), Some("id-1"));
        assert_eq!(req.category.as_deref(), Some("downloads"));

        let minimal = br#"{"addon_id":"nexus"}"#;
        let req2 = parse_request(minimal).expect("minimal payload");
        assert_eq!(req2.addon_id, "nexus");
        assert!(req2.game_directory.is_none());
        assert!(req2.category.is_none());

        assert!(parse_request(br#"{"addon_id":"bad/id"}"#).is_none());
        assert!(parse_request(br#"{"addon_id":""}"#).is_none());
        assert!(
            parse_request(br#"{"addon_id":"nexus","game_directory":"relative/path"}"#).is_none()
        );
        assert!(parse_request(br#"{"addon_id":"nexus","category":"bad cat!"}"#).is_none());
        assert!(parse_request(br#"not json"#).is_none());
    }
}
