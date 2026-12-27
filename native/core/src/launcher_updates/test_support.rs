//! Temporary folders and a local stand-in for the release server.
use super::{Current, Repository};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    ops::Deref,
    path::{Path, PathBuf},
    time::Duration,
};

pub struct Folder(PathBuf);
impl Folder {
    pub fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("peligames-upd1-{name}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}
impl Deref for Folder {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn current(version: &str, format: &'static str) -> Current {
    Current {
        version: version.into(),
        format,
        appimage: format == ".appimage",
        experimental: false,
    }
}

pub fn digest(content: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(content))
}

pub enum Reply {
    Status(u16),
    Body(Vec<u8>),
    /// Announces the whole content, sends the first half and closes the connection.
    Interrupted(Vec<u8>),
    /// Announces the whole content, sends the first half and then nothing more.
    Stalled(Vec<u8>),
}

/// Answers on this machine only. `releases` receives the address packages are published under.
pub fn repository(releases: impl FnOnce(&str) -> Reply, package: Option<Reply>) -> Repository {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let downloads = format!("{address}/download/");
    let releases = releases(&downloads);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = String::new();
            let mut lines = BufReader::new(stream.try_clone().unwrap());
            lines.read_line(&mut request).unwrap();
            let mut header = String::new();
            while lines.read_line(&mut header).unwrap() > 2 {
                header.clear();
            }
            let reply = if request.starts_with("GET /releases ") {
                &releases
            } else {
                package.as_ref().unwrap_or(&Reply::Status(404))
            };
            let (status, length, sent) = match reply {
                Reply::Status(status) => (*status, 0, &[][..]),
                Reply::Body(body) => (200, body.len(), &body[..]),
                Reply::Interrupted(body) | Reply::Stalled(body) => {
                    (200, body.len(), &body[..body.len() / 2])
                }
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status} Test\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(sent);
            let _ = stream.flush();
            if matches!(reply, Reply::Stalled(_)) {
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(20));
                    drop(stream);
                });
            }
        }
    });
    Repository {
        releases: format!("{address}/releases"),
        downloads,
    }
}

/// One published release with packages of `content` in every format, as GitHub lists it.
pub fn release(downloads: &str, tag: &str, content: &[u8]) -> serde_json::Value {
    let version = tag.trim_start_matches('v');
    let arch = std::env::consts::ARCH;
    let names = [
        format!("PeliGames-{version}-1.{arch}.rpm"),
        format!("PeliGames-{arch}.AppImage"),
        format!(
            "PeliGames_{version}_{}.deb",
            if arch == "x86_64" { "amd64" } else { "arm64" }
        ),
        format!("PeliGames_{version}_binaries.sha256"),
    ];
    let assets: Vec<_> = names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            serde_json::json!({
                "id": index + 1,
                "name": name,
                "size": content.len(),
                "digest": digest(content),
                "browser_download_url": format!("{downloads}{tag}/{name}"),
            })
        })
        .collect();
    serde_json::json!({"tag_name": tag, "body": "notes", "assets": assets})
}

pub fn list(releases: &[serde_json::Value]) -> Reply {
    Reply::Body(serde_json::to_vec(releases).unwrap())
}

pub fn run<T>(work: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(work)
}
