//! Typed data for SelectedGameOverview. Source installations are read without repair.
use crate::{
    DesktopServices,
    installation::Record,
    library::{LibraryGame, Sources},
};
pub use peligames_core::{
    analyzer::GameAnalysisResult,
    linux_support::{LinuxSupport, Rating, Reports, Tier},
};
use peligames_core::{installation_records, installation_registry, paths};
use std::path::{Path, PathBuf};
#[derive(Clone, Default)]
pub struct CopyReference {
    pub kind: Option<String>,
    pub base: Option<String>,
    pub dependents: Vec<String>,
}
impl CopyReference {
    pub fn reserved(&self) -> bool {
        !self.dependents.is_empty()
    }
}
#[derive(Clone, Default)]
pub struct Metadata {
    pub directory: Option<String>,
    pub prefix: Option<String>,
    pub executable: Option<String>,
    pub proton: Option<String>,
    pub proton_label: Option<String>,
    pub steam_profile_proton: Option<String>,
    pub steam_pending: bool,
    pub advanced: serde_json::Value,
    pub copy: CopyReference,
}
fn index(root: &Path) -> PathBuf {
    let mapped = paths::layout::join(root, "installed-destinations.json");
    if mapped.is_file() {
        mapped
    } else {
        root.join("installed-destinations.json")
    }
}
fn records(root: &Path) -> Result<Vec<Record>, String> {
    let index = index(root);
    let mut result = Vec::new();
    for dir in installation_records::destinations(&index)? {
        if let Some(record) = installation_registry::peek::<Record>(&index, Path::new(&dir))? {
            result.push(record);
        }
    }
    Ok(result)
}
fn bounded_copy(directory: &str) -> Result<serde_json::Value, String> {
    let path = Path::new(directory).join("copy.json");
    match std::fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(serde_json::Value::Null),
        Err(e) => Err(e.to_string()),
        Ok(m) if !m.is_file() || m.file_type().is_symlink() || m.len() > 2 * 1024 * 1024 => {
            Err("Registro de cópia inválido.".into())
        }
        Ok(_) => serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string()),
    }
}
fn same_location(left: &Path, right: &Path) -> bool {
    left.canonicalize().unwrap_or_else(|_| left.into())
        == right.canonicalize().unwrap_or_else(|_| right.into())
}
impl DesktopServices {
    pub fn game_metadata(&self, sources: &Sources, game: &LibraryGame) -> Result<Metadata, String> {
        if game.external_id.is_some() {
            let mut game = game.clone();
            let saved = crate::external_settings::overlay(
                self.root(),
                &sources.peligames_config,
                &mut game,
            )?;
            let pinned = saved.as_ref().and_then(|s| s.steam_profile_proton.clone());
            let mut label = None;
            if game.info.launcher == "Steam"
                && pinned.is_none()
                && game.platform.as_deref() != Some("native")
            {
                if let Some((proton, name)) = game.info.app_id.as_deref().and_then(|id| {
                    peligames_core::external_settings::steam::selected_proton(
                        &sources.home,
                        game.flatpak,
                        id,
                    )
                }) {
                    game.proton = proton;
                    label = Some(name);
                }
            }
            let steam_pending = self.steam_setup_pending(sources, &game)?;
            return Ok(Metadata {
                directory: game.directory,
                prefix: game.prefix,
                executable: game.executable,
                proton: game.proton,
                proton_label: label,
                steam_profile_proton: pinned,
                steam_pending,
                advanced: serde_json::to_value(saved.map(|s| s.advanced).unwrap_or_default())
                    .map_err(|e| e.to_string())?,
                ..Default::default()
            });
        }
        let mut all = records(self.root())?;
        all.extend(crate::library_recovery::records(self.root())?);
        if sources.peligames_config != self.root() {
            all.extend(records(&sources.peligames_config)?);
        }
        let found = all.iter().find_map(|r| {
            r.entries
                .iter()
                .find(|e| e.path == game.id() && e.launcher == game.info.launcher)
                .map(|e| (r, e))
        });
        let Some((record, entry)) = found else {
            return Ok(Metadata {
                directory: game.directory.clone().or_else(|| {
                    Path::new(game.id())
                        .is_absolute()
                        .then(|| game.id().to_owned())
                }),
                prefix: game.prefix.clone(),
                executable: game.executable.clone(),
                proton: game.proton.clone(),
                ..Default::default()
            });
        };
        let nonempty = |v: &str| (!v.trim().is_empty()).then(|| v.to_owned());
        let mut metadata = Metadata {
            directory: nonempty(&entry.directory),
            prefix: nonempty(&entry.prefix),
            executable: nonempty(&entry.executable),
            proton: nonempty(&entry.proton),
            advanced: serde_json::to_value(&entry.advanced).map_err(|e| e.to_string())?,
            ..Default::default()
        };
        let copy = bounded_copy(&record.directory)?;
        metadata.copy.kind = copy["kind"].as_str().map(str::to_owned);
        if metadata.copy.kind.as_deref() == Some("overlay") {
            metadata.copy.base = copy["source"].as_str().map(str::to_owned);
        }
        for other in &all {
            let copy = bounded_copy(&other.directory)?;
            if copy["kind"] == "overlay" {
                let source = copy["source"]
                    .as_str()
                    .ok_or("Referência de cópia inválida.")?;
                if same_location(Path::new(source), Path::new(&entry.prefix))
                    && !metadata.copy.dependents.contains(&other.name)
                {
                    metadata.copy.dependents.push(other.name.clone());
                }
            }
        }
        Ok(metadata)
    }
    pub fn game_analysis(
        &self,
        game: &LibraryGame,
        metadata: &Metadata,
        network: bool,
    ) -> Result<GameAnalysisResult, String> {
        let directory = metadata
            .directory
            .clone()
            .ok_or("Diretório do jogo indisponível.")?;
        let steam_app_id = (game.info.launcher == "Steam")
            .then(|| game.info.app_id.clone())
            .flatten();
        crate::proton::runtime()?.block_on(peligames_core::analyzer::analyze_game(
            self.root().into(),
            directory,
            Some(game.info.name.clone()),
            steam_app_id,
            network,
        ))
    }
    pub fn game_release_date(&self, game: &LibraryGame) -> Result<Option<String>, String> {
        if game.info.launcher != "Steam" {
            return Ok(None);
        }
        let Some(id) = game.info.app_id.clone() else {
            return Ok(None);
        };
        crate::proton::runtime()?
            .block_on(peligames_core::release_date::fetch_steam_release_date(
                self.root(),
                id,
            ))
            .map(Some)
    }
    /// What Steam and ProtonDB tell about the game on Linux. `None` when Steam does not have it.
    pub fn linux_support(&self, game: &LibraryGame) -> Result<Option<LinuxSupport>, String> {
        let steam = (game.info.launcher == "Steam").then_some(game.info.app_id.as_deref());
        let id = match steam {
            Some(id) => Some(id.and_then(|id| id.parse().ok()).ok_or("Steam game without a number")?),
            None => None,
        };
        let found = peligames_core::linux_support::fetch(self.root(), id, &game.info.name);
        crate::proton::runtime()?.block_on(found)
    }
    pub fn open_game_folder(&self, path: &str) -> Result<(), String> {
        if !Path::new(path).is_absolute() || !Path::new(path).is_dir() {
            return Err("Pasta indisponível.".into());
        }
        open_with_desktop(Path::new(path)).map_err(|e| format!("Failed to open folder: {e}"))
    }

    /// Opens a media or text file with the program the desktop associates with it. Ends when
    /// the desktop answers; no thread of the caller waits for it.
    pub async fn open_local_file(&self, path: &str) -> Result<(), String> {
        let opened = open_with("xdg-open", &viewable_file(path)?);
        match opened.map_err(|e| format!("Failed to open file: {e}"))?.await {
            Ok(false) => Err("No program opened the file".into()),
            _ => Ok(()),
        }
    }
}

fn open_with_desktop(path: &Path) -> std::io::Result<()> {
    open_with("xdg-open", path).map(|_| ())
}

/// Some desktops keep the opener running until the viewer closes. An error after this long
/// comes from the viewer, not from the attempt to open.
const OPENING: std::time::Duration = std::time::Duration::from_secs(10);

/// Fails when the program does not exist. The answer says whether it opened the path; the
/// program is collected in the background when it ends, so it does not stay as a zombie.
fn open_with(program: &str, path: &Path) -> std::io::Result<tokio::sync::oneshot::Receiver<bool>> {
    let started = std::time::Instant::now();
    let mut child = std::process::Command::new(program)
        .arg(path)
        .env_remove("LD_LIBRARY_PATH")
        .spawn()
        .map_err(|e| std::io::Error::new(e.kind(), format!("{program}: {e}")))?;
    let (answer, opened) = tokio::sync::oneshot::channel();
    std::thread::Builder::new()
        .name("desktop-opener".into())
        .spawn(move || {
            let refused = child.wait().is_ok_and(|status| !status.success());
            let _ = answer.send(!refused || started.elapsed() > OPENING);
        })?;
    Ok(opened)
}

/// File types that a viewer opens. Programs, scripts and desktop entries stay out, because
/// the associated program would run them.
const VIEWABLE: &[&str] = &[
    "mp4", "mkv", "webm", "mov", "avi", "png", "jpg", "jpeg", "webp", "avif", "gif", "bmp", "mp3",
    "ogg", "opus", "flac", "wav", "m4a", "txt", "log", "md", "ini", "json", "pdf",
];

/// Resolves links first, so the checked file is the one that opens.
fn viewable_file(path: &str) -> Result<PathBuf, String> {
    if !Path::new(path).is_absolute() {
        return Err("Arquivo indisponível.".into());
    }
    let file = std::fs::canonicalize(path).map_err(|_| "Arquivo indisponível.")?;
    if !file.is_file() {
        return Err("Arquivo indisponível.".into());
    }
    let viewable = file
        .extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| VIEWABLE.contains(&value.to_ascii_lowercase().as_str()));
    if !viewable {
        return Err("Este tipo de arquivo não pode ser aberto por aqui.".into());
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opener_answers_when_it_refuses_the_path_or_does_not_exist() {
        let path = std::env::temp_dir();
        let opened = |program| open_with(program, &path).map(|answer| answer.blocking_recv());
        assert_eq!(opened("true").unwrap(), Ok(true));
        assert_eq!(opened("false").unwrap(), Ok(false));
        let missing = opened("peligames-no-such-opener").unwrap_err();
        assert_eq!(missing.kind(), std::io::ErrorKind::NotFound);
        assert!(missing.to_string().contains("peligames-no-such-opener"));
    }
    fn fixture(name: &str) -> (PathBuf, DesktopServices, DesktopServices, LibraryGame) {
        use std::os::unix::fs::PermissionsExt;
        let root =
            std::env::temp_dir().join(format!("peligames-details-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("game")).unwrap();
        let source = DesktopServices::open(root.join("stable-config")).unwrap();
        let host = DesktopServices::open(root.join("experiment-config")).unwrap();
        let runner = root.join("GE-fixture");
        std::fs::create_dir_all(&runner).unwrap();
        std::fs::write(runner.join("proton"), b"#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(
            runner.join("proton"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        let exe = root.join("game/Game.exe");
        let mut bytes = vec![0; 134];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60..64].copy_from_slice(&128u32.to_le_bytes());
        bytes[128..132].copy_from_slice(b"PE\0\0");
        bytes[132..134].copy_from_slice(&0x8664u16.to_le_bytes());
        std::fs::write(&exe, bytes).unwrap();
        std::fs::write(root.join("game/nvngx_dlss.dll"), b"fixture").unwrap();
        let game = source
            .add_existing_game(crate::installation::InstallationRequest {
                name: "Details fixture".into(),
                directory: root.join("prefix").to_string_lossy().into_owned(),
                executable: exe.to_string_lossy().into_owned(),
                proton: runner.to_string_lossy().into_owned(),
                cover_url: None,
            })
            .unwrap()
            .remove(0);
        (root, source, host, game)
    }
    #[test]
    fn only_existing_media_and_text_files_reach_the_desktop() {
        let root = std::env::temp_dir().join(format!("peligames-viewable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("folder.mkv")).unwrap();
        for name in ["Chefe final.MKV", "game.exe", "entry.desktop", "run.sh", "noext"] {
            std::fs::write(root.join(name), b"fixture").unwrap();
        }
        std::os::unix::fs::symlink(root.join("run.sh"), root.join("disguised.mp4")).unwrap();
        std::os::unix::fs::symlink(root.join("Chefe final.MKV"), root.join("linked.mkv")).unwrap();
        let check = |name: &str| viewable_file(root.join(name).to_str().unwrap());
        let video = std::fs::canonicalize(root.join("Chefe final.MKV")).unwrap();
        assert_eq!(check("Chefe final.MKV").unwrap(), video);
        assert_eq!(check("linked.mkv").unwrap(), video);
        for name in [
            "game.exe",
            "entry.desktop",
            "run.sh",
            "noext",
            "disguised.mp4",
            "folder.mkv",
            "missing.mkv",
        ] {
            assert!(check(name).is_err(), "{name}");
        }
        assert!(viewable_file("Chefe final.MKV").is_err());
        assert!(viewable_file("https://example.com/video.mp4").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn metadata_uses_real_registration_and_never_repairs_source_manifests() {
        let (root, source, host, game) = fixture("readonly");
        let manifest = root.join("prefix/installation.json");
        std::fs::remove_file(&manifest).unwrap();
        let sources = Sources {
            home: root.join("home"),
            peligames_config: source.root().into(),
        };
        let info = host.game_metadata(&sources, &game).unwrap();
        assert_eq!(info.directory.as_deref(), root.join("game").to_str());
        assert_eq!(info.prefix.as_deref(), root.join("prefix").to_str());
        assert_eq!(
            info.executable.as_deref(),
            root.join("game/Game.exe").to_str()
        );
        assert!(!manifest.exists());
        let analysis = host.game_analysis(&game, &info, false).unwrap();
        assert_eq!(analysis.platform, "Windows (Proton / Wine)");
        assert_eq!(analysis.architecture, "64-bits");
        assert_eq!(analysis.upscalers, Some(vec!["DLSS".into()]));
        assert!(paths::layout::join(host.root(), "analyzer_cache.json").is_file());
        assert!(!paths::layout::join(source.root(), "analyzer_cache.json").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn overlay_dependency_reserves_the_base_using_the_original_source_reference() {
        let (root, source, host, game) = fixture("reserved");
        let runner = root.join("GE-fixture");
        let copy = source.add_existing_game(crate::installation::InstallationRequest {
            name: "Overlay fixture".into(),
            directory: root.join("copy").to_string_lossy().into_owned(),
            executable: root.join("game/Game.exe").to_string_lossy().into_owned(),
            proton: runner.to_string_lossy().into_owned(),
            cover_url: None,
        });
        assert!(copy.is_ok());
        std::fs::write(
            root.join("copy/copy.json"),
            serde_json::to_vec(&serde_json::json!({"kind":"overlay","source":root.join("prefix")}))
                .unwrap(),
        )
        .unwrap();
        let info = host
            .game_metadata(
                &Sources {
                    home: root.join("home"),
                    peligames_config: source.root().into(),
                },
                &game,
            )
            .unwrap();
        assert!(info.copy.reserved());
        assert_eq!(info.copy.dependents, vec!["Overlay fixture"]);
        std::fs::remove_dir_all(root).unwrap();
    }
}
