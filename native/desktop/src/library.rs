use peligames_core::library::GameInfo;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LibraryGame {
    pub info: GameInfo,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub minutes: u64,
    #[serde(default)]
    pub last_played: u64,
    #[serde(default)]
    pub banner_url: Option<String>,
    #[serde(default)]
    pub automatic_cover_url: Option<String>,
    #[serde(default)]
    pub executable: Option<String>,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub external_id: Option<String>,
    #[serde(default)]
    pub external_store: Option<String>,
    #[serde(default)]
    pub flatpak: bool,
    #[serde(default)]
    pub prefix: Option<String>,
    #[serde(default)]
    pub proton: Option<String>,
    #[serde(default)]
    pub directory: Option<String>,
}
impl LibraryGame {
    pub fn from_info(info: GameInfo) -> Self {
        Self {
            info,
            favorite: false,
            minutes: 0,
            last_played: 0,
            banner_url: None,
            automatic_cover_url: None,
            executable: None,
            platform: None,
            category: None,
            external_id: None,
            external_store: None,
            flatpak: false,
            prefix: None,
            proton: None,
            directory: None,
        }
    }
    pub fn id(&self) -> &str {
        &self.info.path
    }
    pub fn is_launchable(&self) -> bool {
        peligames_core::external_launchers::is_launchable(
            &self.info.launcher,
            self.info.app_id.as_deref(),
            self.external_store.as_deref(),
            &self.info.name,
        )
    }
}
#[derive(Serialize, Deserialize)]
struct CachedGame {
    #[serde(flatten)]
    game: LibraryGame,
    #[serde(default, skip_serializing_if = "is_false")]
    unavailable: bool,
}

fn is_false(value: &bool) -> bool {
    !value
}

pub(crate) fn save(root: &Path, games: &[LibraryGame]) -> Result<(), String> {
    let unavailable = cached_entries(root)?
        .into_iter()
        .filter(|entry| entry.unavailable)
        .map(|entry| entry.game);
    save_index(root, games, unavailable)
}

fn save_index(
    root: &Path,
    games: &[LibraryGame],
    unavailable: impl IntoIterator<Item = LibraryGame>,
) -> Result<(), String> {
    let path = peligames_core::paths::layout::join(root, "library/native-library.json");
    fs::create_dir_all(path.parent().ok_or("Invalid library directory")?)
        .map_err(|e| e.to_string())?;
    let entries: Vec<_> = games
        .iter()
        .cloned()
        .map(|game| CachedGame {
            game,
            unavailable: false,
        })
        .chain(
            unavailable
                .into_iter()
                .filter(|entry| !games.iter().any(|game| same_installation(game, entry)))
                .map(|game| CachedGame {
                    game,
                    unavailable: true,
                }),
        )
        .collect();
    peligames_mod_config::write_atomic(
        &path,
        &serde_json::to_string_pretty(&entries).map_err(|e| e.to_string())?,
    )
}

fn cached_entries(root: &Path) -> Result<Vec<CachedGame>, String> {
    let path = peligames_core::paths::layout::join(root, "library/native-library.json");
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.to_string()),
    }
}

pub(crate) fn cached(root: &Path) -> Result<Vec<LibraryGame>, String> {
    Ok(cached_entries(root)?
        .into_iter()
        .filter(|entry| !entry.unavailable)
        .map(|entry| entry.game)
        .collect())
}

/// Roots for library discovery and activity tracking.
#[derive(Clone, Debug)]
pub struct Sources {
    pub home: std::path::PathBuf,
    pub peligames_config: std::path::PathBuf,
}
pub struct Snapshot {
    pub games: Vec<LibraryGame>,
    /// Games that a launcher of the library installed and came in now.
    pub added: Vec<String>,
    pub warnings: Vec<String>,
}
pub fn detect_game_platform(
    path: &Path,
    app_id: Option<&str>,
    executable: Option<&str>,
) -> Option<String> {
    let check_binary_header = |file: &Path| -> Option<&'static str> {
        use std::io::Read;
        let mut f = fs::File::open(file).ok()?;
        let mut magic = [0u8; 4];
        let n = f.read(&mut magic).ok()?;
        if n >= 4 && magic == [0x7f, b'E', b'L', b'F'] {
            return Some("native");
        }
        if n >= 2 && magic[0] == b'M' && magic[1] == b'Z' {
            return Some("proton");
        }
        None
    };

    if let Some(exe) = executable.map(str::trim).filter(|s| !s.is_empty()) {
        let exe_path = Path::new(exe);
        let ext = exe_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ["exe", "msi", "bat"].contains(&ext.as_str()) {
            return Some("proton".into());
        }
        if let Some(kind) = check_binary_header(exe_path) {
            return Some(kind.into());
        }
    }

    // The manifest of a Steam game may name the platform that was chosen for it.
    let manifest = app_id.and_then(|id| crate::platform_memory::steam_manifest(path, id));
    if let Some(content) = manifest.as_ref().and_then(|file| fs::read_to_string(file).ok()) {
        let lower = content.to_ascii_lowercase();
        if lower.contains("\"platform_override_dest\"") {
            if lower.contains("\"windows\"") {
                return Some("proton".into());
            }
            if lower.contains("\"linux\"") {
                return Some("native".into());
            }
        }
    }

    // Bounded directory scan (up to depth 4, max 1500 entries) for .exe (MZ) or Linux ELF binaries
    if path.is_dir() {
        let mut stack = vec![(path.to_path_buf(), 0usize)];
        let mut visited = 0usize;
        let mut found_exe = false;
        let mut found_elf = false;
        while let Some((dir, depth)) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                visited += 1;
                if visited > 1500 {
                    break;
                }
                let entry_path = entry.path();
                let name = entry
                    .file_name()
                    .to_string_lossy()
                    .to_ascii_lowercase();
                let Ok(ft) = entry.file_type() else {
                    continue;
                };
                if ft.is_dir() {
                    if depth < 3
                        && !matches!(
                            name.as_str(),
                            "redist"
                                | "_commonredist"
                                | "directx"
                                | "vcredist"
                                | "dotnet"
                                | "compatdata"
                                | "pfx"
                                | "steamlinuxruntime"
                                | "node_modules"
                                | ".git"
                        )
                    {
                        stack.push((entry_path, depth + 1));
                    }
                    continue;
                }
                if !ft.is_file() {
                    continue;
                }
                if ["crash", "unins", "setup", "installer", "reporter", "helper"]
                    .iter()
                    .any(|skip| name.contains(skip))
                {
                    continue;
                }
                let ext = entry_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if ext == "exe" {
                    if check_binary_header(&entry_path) == Some("proton") {
                        found_exe = true;
                        break;
                    }
                } else if matches!(ext.as_str(), "" | "x86_64" | "x86" | "bin")
                    && check_binary_header(&entry_path) == Some("native")
                {
                    found_elf = true;
                }
            }
            if found_exe || visited > 1500 {
                break;
            }
        }
        if found_exe {
            return Some("proton".into());
        }
        if found_elf {
            return Some("native".into());
        }
    }

    if let (Some(steamapps), Some(id)) = (manifest.as_deref().and_then(Path::parent), app_id)
        && steamapps.join("compatdata").join(id).is_dir()
    {
        return Some("proton".into());
    }

    None
}

fn normalized_path(path: &str) -> String {
    let forward = path.replace('\\', "/");
    if forward.len() > 1 {
        forward.trim_end_matches('/').to_string()
    } else {
        forward
    }
}

fn canonical_path(path: &str) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(normalized_path(path)))
}

fn is_canonical_path(path: &str) -> bool {
    fs::canonicalize(path)
        .ok()
        .is_some_and(|resolved| resolved == Path::new(&normalized_path(path)))
}

fn is_flatpak_steam_path(path: &str) -> bool {
    normalized_path(path).contains(".var/app/com.valvesoftware.Steam")
}

/// Never matches by title alone so duplicated `PeliGames` copies with distinct folders stay separate.
fn same_installation(a: &LibraryGame, b: &LibraryGame) -> bool {
    if a.info.launcher != b.info.launcher {
        return false;
    }
    if a.id() == b.id() {
        return true;
    }
    if a.info.launcher == "Steam" {
        if let (Some(left), Some(right)) = (
            a.info.app_id.as_deref().filter(|s| !s.is_empty()),
            b.info.app_id.as_deref().filter(|s| !s.is_empty()),
        ) {
            if left == right
                && (is_flatpak_steam_path(&a.info.path) == is_flatpak_steam_path(&b.info.path)
                    || canonical_path(&a.info.path) == canonical_path(&b.info.path))
            {
                return true;
            }
            // Different games in different folders: known without asking the disk, which may be
            // slow, while the window waits for the saved library.
            if left != right && Path::new(&a.info.path).file_name() != Path::new(&b.info.path).file_name() {
                return false;
            }
        }
        return canonical_path(&a.info.path) == canonical_path(&b.info.path);
    }
    if let (Some(left), Some(right)) = (
        a.external_id.as_deref().filter(|s| !s.is_empty()),
        b.external_id.as_deref().filter(|s| !s.is_empty()),
    ) {
        return left == right;
    }
    canonical_path(&a.info.path) == canonical_path(&b.info.path)
}

fn fold_metadata(target: &mut LibraryGame, other: LibraryGame, prefer_other_info: bool) {
    target.favorite |= other.favorite;
    target.minutes = target.minutes.max(other.minutes);
    target.last_played = target.last_played.max(other.last_played);
    let target_local = target
        .info
        .cover_url
        .as_deref()
        .and_then(local_artwork_path)
        .map(|p| p.to_string_lossy().into_owned());
    let other_local = other
        .info
        .cover_url
        .as_deref()
        .and_then(local_artwork_path)
        .map(|p| p.to_string_lossy().into_owned());
    if prefer_other_info {
        target.automatic_cover_url = other
            .automatic_cover_url
            .or_else(|| other.info.cover_url.clone())
            .or_else(|| target.automatic_cover_url.take());
        target.info = other.info;
        if target
            .info
            .cover_url
            .as_deref()
            .is_none_or(|url| local_artwork_path(url).is_none())
            && let Some(local) = other_local.or(target_local)
        {
            target.info.cover_url = Some(local);
        }
        target.banner_url = other.banner_url.or_else(|| target.banner_url.take());
        target.platform = other.platform.or_else(|| target.platform.take());
        target.executable = other.executable.or_else(|| target.executable.take());
        target.category = other.category.or_else(|| target.category.take());
        target.external_id = other.external_id.or_else(|| target.external_id.take());
        target.external_store = other.external_store.or_else(|| target.external_store.take());
        target.flatpak = other.flatpak;
        target.prefix = other.prefix.or_else(|| target.prefix.take());
        target.proton = other.proton.or_else(|| target.proton.take());
        target.directory = other.directory.or_else(|| target.directory.take());
    } else {
        target.automatic_cover_url = target
            .automatic_cover_url
            .take()
            .or(other.automatic_cover_url)
            .or_else(|| other.info.cover_url.clone());
        if target.info.cover_url.is_none() {
            target.info.cover_url = other_local.or(other.info.cover_url);
        } else if target
            .info
            .cover_url
            .as_deref()
            .is_none_or(|url| local_artwork_path(url).is_none())
            && let Some(local) = other_local
        {
            target.info.cover_url = Some(local);
        }
        target.banner_url = target.banner_url.take().or(other.banner_url);
        target.platform = target.platform.take().or(other.platform);
        target.executable = target.executable.take().or(other.executable);
        target.category = target.category.take().or(other.category);
        target.external_id = target.external_id.take().or(other.external_id);
        target.external_store = target.external_store.take().or(other.external_store);
        target.flatpak |= other.flatpak;
        target.prefix = target.prefix.take().or(other.prefix);
        target.proton = target.proton.take().or(other.proton);
        target.directory = target.directory.take().or(other.directory);
    }
}

fn deduplicate(games: &mut Vec<LibraryGame>) {
    let mut unique: Vec<LibraryGame> = Vec::with_capacity(games.len());
    for game in games.drain(..) {
        if let Some(existing) = unique.iter_mut().find(|g| same_installation(g, &game)) {
            let prefer_incoming = is_canonical_path(&game.info.path)
                && !is_canonical_path(&existing.info.path);
            fold_metadata(existing, game, prefer_incoming);
        } else {
            unique.push(game);
        }
    }
    *games = unique;
}

fn merge(games: &mut Vec<LibraryGame>, game: LibraryGame) {
    if let Some(known) = games.iter_mut().find(|g| same_installation(g, &game)) {
        fold_metadata(known, game, true);
    } else {
        games.push(game);
    }
}
fn is_external_installation(game: &LibraryGame) -> bool {
    matches!(
        game.info.launcher.as_str(),
        "Steam" | "Heroic" | "Epic Games" | "Lutris" | "Faugus" | "Bottles"
            | peligames_core::external_launchers::BATTLE_NET
    )
}

pub fn discover(sources: &Sources, root: &Path) -> Result<Snapshot, String> {
    // A broken writable index must not be overwritten by a partial scan.
    let mut warnings = Vec::new();
    let index = crate::installation::index(root);
    let changes = peligames_core::launcher_games::register_installed_at(&index)
        .unwrap_or_else(|error| {
            warnings.push(error);
            Default::default()
        });
    if !changes.removed.is_empty() {
        prune_ids(root, &changes.removed)?;
        let folders = crate::uninstall::shortcut_directories(&sources.home);
        if let Err(error) = peligames_core::desktop_shortcuts::remove_at(&folders, &changes.removed) {
            warnings.push(error);
        }
    }
    let mut games = read(root)?;
    let mut discovered = Vec::new();
    let mut platforms = crate::platform_memory::PlatformMemory::open(root);
    for flatpak in [false, true] {
        for info in peligames_core::steam::scan_steam_main(&sources.home, flatpak) {
            let app_id = info.app_id.as_deref();
            let platform = platforms.platform(&info.path, app_id, None, || {
                detect_game_platform(Path::new(&info.path), app_id, None)
            });
            let directory = Some(info.path.clone());
            let prefix = Path::new(&info.path)
                .ancestors()
                .find(|p| p.file_name().is_some_and(|n| n == "steamapps"))
                .and_then(|p| {
                    info.app_id
                        .as_deref()
                        .map(|id| p.join("compatdata").join(id).join("pfx"))
                })
                .filter(|p| p.is_dir())
                .map(|p| p.to_string_lossy().into_owned());
            let external_id = info.app_id.as_deref().map(|id| {
                peligames_core::external_launchers::launcher_identity("Steam", id, None, flatpak)
            });
            merge(
                &mut discovered,
                LibraryGame {
                    automatic_cover_url: info.cover_url.clone(),
                    info,
                    favorite: false,
                    minutes: 0,
                    last_played: 0,
                    banner_url: None,
                    executable: None,
                    platform,
                    category: None,
                    external_id,
                    external_store: None,
                    flatpak,
                    prefix,
                    proton: None,
                    directory,
                },
            );
        }
    }
    for ext in peligames_core::external_launchers::scan(&sources.home) {
        let platform = if ext.native_linux {
            Some("native".into())
        } else if ext.prefix.is_some() || ext.proton.is_some() {
            Some("proton".into())
        } else {
            let executable = ext.executable.as_deref();
            platforms.platform(&ext.path, None, executable, || {
                detect_game_platform(Path::new(&ext.path), None, executable)
            })
        };
        let cover_url = ext.cover_url;
        merge(
            &mut discovered,
            LibraryGame {
                info: GameInfo {
                    name: ext.name,
                    path: ext.path,
                    app_id: ext.app_id,
                    cover_url: cover_url.clone(),
                    launcher: ext.launcher,
                },
                favorite: false,
                minutes: 0,
                last_played: 0,
                banner_url: None,
                automatic_cover_url: cover_url,
                executable: ext.executable,
                platform,
                category: None,
                external_id: Some(ext.external_id),
                external_store: ext.external_store,
                flatpak: ext.flatpak,
                prefix: ext.prefix,
                proton: ext.proton,
                directory: Some(ext.directory),
            },
        );
    }
    // Without it the next opening only takes longer.
    let _ = platforms.save();
    games.retain(|game| {
        !is_external_installation(game)
            || discovered.iter().any(|entry| same_installation(game, entry))
    });
    for game in discovered {
        merge(&mut games, game);
    }
    if sources.peligames_config != root {
        let mapped = peligames_core::paths::layout::join(
            &sources.peligames_config,
            "installed-destinations.json",
        );
        let legacy = sources.peligames_config.join("installed-destinations.json");
        let index = if mapped.is_file() { mapped } else { legacy };
        match peligames_core::installation_records::destinations(&index) {
            Ok(destinations) => {
                for destination in destinations {
                    // peek never repairs, migrates, locks or writes the original records.
                    match peligames_core::installation_registry::peek::<crate::installation::Record>(
                        &index,
                        Path::new(&destination),
                    ) {
                        Ok(Some(record)) => {
                            for entry in record.entries {
                                merge(&mut games, crate::installation::view(entry));
                            }
                        }
                        Ok(None) => {}
                        Err(error) => warnings.push(error),
                    }
                }
            }
            Err(error) => warnings.push(error),
        }
    }
    let overrides = crate::library_overrides::Overrides::read(root)?;
    let localstorage = sources
        .peligames_config
        .join("webview/localstorage/tauri_localhost_0.localstorage");
    if localstorage.is_file() {
        let saved = peligames_core::legacy_artwork::SavedArtwork::read(&localstorage);
        for game in &mut games {
            if overrides.explicit_cover(game) {
                continue;
            }
            game.automatic_cover_url = saved
                .automatic_for(&game.info, &sources.peligames_config)
                .or_else(|| game.automatic_cover_url.clone());
            if let Some(cover) = saved.cover_for(&game.info, &sources.peligames_config) {
                game.info.cover_url = Some(cover);
            }
        }
    }
    refresh_activity(&sources.home, &sources.peligames_config, &mut games);
    if sources.peligames_config != root {
        refresh_activity(&sources.home, root, &mut games);
    }
    deduplicate(&mut games);
    games.sort_by(|a, b| a.info.name.to_lowercase().cmp(&b.info.name.to_lowercase()));
    let _update = ARTWORK_INDEX.lock().map_err(|e| e.to_string())?;
    let mut unavailable = Vec::new();
    for entry in cached_entries(root)? {
        let saved = entry.game;
        if let Some(game) = games.iter_mut().find(|game| same_installation(game, &saved)) {
            if entry.unavailable {
                game.favorite |= saved.favorite;
                game.minutes = game.minutes.max(saved.minutes);
                game.last_played = game.last_played.max(saved.last_played);
            }
            if game.info.cover_url.as_deref().and_then(local_artwork_path).is_none()
                && let Some(cover) = saved.info.cover_url.filter(|path| local_artwork_path(path).is_some())
            {
                game.automatic_cover_url = Some(cover.clone());
                game.info.cover_url = Some(cover);
            }
            if game.banner_url.as_deref().and_then(local_artwork_path).is_none() {
                game.banner_url = saved.banner_url.filter(|path| local_artwork_path(path).is_some())
                    .or(game.banner_url.take());
            }
        } else if is_external_installation(&saved) {
            // Keep user metadata in the index so a remount or reinstall can restore it.
            unavailable.push(saved);
        }
    }
    overrides.apply(&mut games);
    resolve_cached_artwork(root, &mut games);
    save_index(root, &games, unavailable)?;
    Ok(Snapshot { games, added: changes.added, warnings })
}
pub fn scan(home: &Path, root: &Path) -> Result<Vec<LibraryGame>, String> {
    discover(
        &Sources {
            home: home.into(),
            peligames_config: root.into(),
        },
        root,
    )
    .map(|snapshot| snapshot.games)
}

pub fn add(root: &Path, game: LibraryGame) -> Result<Vec<LibraryGame>, String> {
    if game.info.name.trim().is_empty() || !Path::new(&game.info.path).is_absolute() {
        return Err("Informe o nome e um caminho absoluto para o jogo.".into());
    }
    crate::library_overrides::restore(root, &game)?;
    let mut games = read(root)?;
    if let Some(known) = games.iter_mut().find(|g| g.id() == game.id()) {
        *known = game;
    } else {
        games.push(game);
    }
    save(root, &games)?;
    Ok(games)
}
pub(crate) fn prune_ids(
    root: &Path,
    ids: &std::collections::BTreeSet<String>,
) -> Result<Vec<LibraryGame>, String> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let _update = ARTWORK_INDEX.lock().map_err(|error| error.to_string())?;
    let (removed, kept): (Vec<_>, Vec<_>) = cached(root)?.into_iter().partition(|game| {
        game.info.launcher == "PeliGames" && ids.contains(game.id())
    });
    if !removed.is_empty() {
        save(root, &kept)?;
    }
    Ok(removed)
}

pub fn remove(root: &Path, id: &str) -> Result<Vec<LibraryGame>, String> {
    let mut games = read(root)?;
    if let Some(game) = games.iter().find(|g| g.id() == id) {
        crate::library_overrides::hide(root, game)?;
    }
    games.retain(|game| game.id() != id);
    save(root, &games)?;
    Ok(games)
}

pub fn read(root: &Path) -> Result<Vec<LibraryGame>, String> {
    let mut games = cached(root)?;
    let (installed, hidden_executables) = super::installation::entries_and_hidden(root)?;
    games.retain(|game| !hidden_executables.contains(game.id()));
    for game in installed.into_iter().chain(
        super::library_recovery::entries(root)?.into_iter()
            .filter(|game| !hidden_executables.contains(game.id())),
    ) {
        if let Some(existing) = games.iter_mut().find(|e| e.id() == game.id()) {
            let cached_cover = existing.info.cover_url.take();
            let automatic = existing.automatic_cover_url.take();
            existing.info = game.info;
            if existing.info.cover_url.as_deref().and_then(local_artwork_path).is_none() {
                existing.info.cover_url = cached_cover
                    .filter(|path| local_artwork_path(path).is_some())
                    .or(existing.info.cover_url.take());
            }
            existing.automatic_cover_url = game.automatic_cover_url
                .filter(|path| local_artwork_path(path).is_some())
                .or(automatic)
                .or_else(|| existing.info.cover_url.clone());
            existing.platform = game.platform;
            existing.executable = game.executable;
            existing.category = game.category;
        } else {
            games.push(game);
        }
    }
    for game in &mut games {
        crate::external_settings::overlay(root,root,game)?;
        if game.platform.is_none() {
            game.platform = detect_game_platform(
                Path::new(&game.info.path),
                game.info.app_id.as_deref(),
                game.executable.as_deref(),
            );
        }
    }
    deduplicate(&mut games);
    games.sort_by(|a, b| a.info.name.to_lowercase().cmp(&b.info.name.to_lowercase()));
    crate::library_overrides::Overrides::read(root)?.apply(&mut games);
    resolve_cached_artwork(root, &mut games);
    Ok(games)
}

pub fn refresh_activity(home: &Path, root: &Path, games: &mut [LibraryGame]) {
    let records = peligames_core::game_activity::read_at(
        home,
        &peligames_core::paths::layout::join(root, "playtime.json"),
    );
    for game in games {
        let key = match game.info.launcher.as_str() {
            "PeliGames" => Some(format!("PeliGames:{}", game.info.path)),
            "Steam" => game.info.app_id.as_ref().map(|id| format!("Steam:{id}")),
            "Heroic" => game.info.app_id.as_ref().map(|id| {
                format!(
                    "Heroic:{}:{id}",
                    if game.flatpak { "flatpak" } else { "native" }
                )
            }),
            "Lutris" => game.info.app_id.as_ref().map(|id| {
                format!(
                    "Lutris:{}:{id}",
                    if game.flatpak { "flatpak" } else { "native" }
                )
            }),
            "Epic Games" => game.info.app_id.as_ref().map(|id| {
                format!(
                    "Epic Games:{}:{id}",
                    if game.flatpak { "flatpak" } else { "native" }
                )
            }),
            _ => None,
        };
        if let Some(record) = key.and_then(|key| records.get(&key)) {
            game.minutes = record.minutes;
            game.last_played = record.last_played;
        }
        if game.info.launcher != "PeliGames"
            && let Some(record) = records.get(&format!("PeliGames:{}", game.info.path))
        {
            game.minutes = game.minutes.max(record.minutes);
            game.last_played = game.last_played.max(record.last_played);
        }
    }
}
pub fn favorite(root: &Path, id: &str) -> Result<Vec<LibraryGame>, String> {
    let mut games = read(root)?;
    let game = games
        .iter_mut()
        .find(|g| g.id() == id)
        .ok_or("Jogo não encontrado na biblioteca.")?;
    game.favorite = !game.favorite;
    save(root, &games)?;
    Ok(games)
}

/// Accept paths and file URLs emitted by the existing cover cache.
pub fn local_artwork_path(value: &str) -> Option<std::path::PathBuf> {
    let path = if value.starts_with("file:") {
        peligames_core::artwork::local_path(value)?
    } else {
        std::path::PathBuf::from(value)
    };
    path.is_file().then_some(path)
}
/// Resolve remote cover URLs and missing Steam banners from already-cached files
/// in `<root>/covers` so startup renders cached artwork on the first frame.
pub fn resolve_cached_artwork(root: &Path, games: &mut [LibraryGame]) {
    let covers_dir = peligames_core::paths::layout::join(root, "covers");
    let index = peligames_core::artwork::cached_index(&covers_dir);
    let has_index = !index.is_empty();
    let dir_exists = covers_dir.is_dir();
    if !has_index && !dir_exists {
        return;
    }
    let find_url = |url: &str| -> Option<String> {
        index
            .get(&peligames_core::artwork::url_identity(url))
            .filter(|p| p.is_file())
            .map(|p| p.to_string_lossy().into_owned())
    };
    for game in games {
        if let Some(url) = game.info.cover_url.as_deref()
            && local_artwork_path(url).is_none()
            && let Some(cached_path) = find_url(url)
        {
            if game.automatic_cover_url.as_deref() == Some(url) || game.automatic_cover_url.is_none() {
                game.automatic_cover_url = Some(cached_path.clone());
            }
            game.info.cover_url = Some(cached_path);
        } else if game.info.cover_url.is_none()
            && game.info.launcher == "Steam"
            && let Some(id) = game
                .info
                .app_id
                .as_deref()
                .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        {
            let candidates = [
                format!("https://steamcdn-a.akamaihd.net/steam/apps/{id}/library_600x900.jpg"),
                format!("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{id}/library_600x900.jpg"),
            ];
            if let Some(cached_path) = candidates.iter().find_map(|u| find_url(u)) {
                game.automatic_cover_url.get_or_insert_with(|| cached_path.clone());
                game.info.cover_url = Some(cached_path);
            }
        }
        if game.banner_url.as_deref().is_none_or(|b| local_artwork_path(b).is_none())
            && game.info.launcher == "Steam"
            && let Some(id) = game
                .info
                .app_id
                .as_deref()
                .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        {
            let hero_url = format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/library_hero.jpg");
            if let Some(cached_banner) = find_url(&hero_url) {
                game.banner_url = Some(cached_banner);
            } else if dir_exists {
                let stem = format!(
                    "{}-cover",
                    peligames_core::paths::names::slug(&format!("{}-banner", game.info.name))
                );
                for ext in ["jpg", "png", "webp"] {
                    let candidate = covers_dir.join(format!("{stem}.{ext}"));
                    if candidate.is_file() {
                        game.banner_url = Some(candidate.to_string_lossy().into_owned());
                        break;
                    }
                }
            }
        }
    }
}

static ARTWORK_INDEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Persist resolved local artwork paths back to `native-library.json` when present.
pub fn save_artwork_paths(
    root: &Path,
    updates: &[(String, String, Option<String>, Option<String>)],
) -> Result<(), String> {
    if updates.is_empty() {
        return Ok(());
    }
    let _update = ARTWORK_INDEX.lock().map_err(|e| e.to_string())?;
    let mut games = cached(root)?;
    if games.is_empty() {
        return Ok(());
    }
    let overrides = crate::library_overrides::Overrides::read(root)?;
    let mut changed = false;
    for (id, launcher, cover, banner) in updates {
        let Some(game) = games
            .iter_mut()
            .find(|g| g.id() == id && g.info.launcher == *launcher)
        else {
            continue;
        };
        if let Some(cover_path) = cover.as_ref().filter(|p| local_artwork_path(p).is_some())
            && !overrides.explicit_cover(game)
            && game.info.cover_url.as_deref() != Some(cover_path.as_str())
        {
            game.automatic_cover_url = Some(cover_path.clone());
            game.info.cover_url = Some(cover_path.clone());
            changed = true;
        }
        if let Some(banner_path) = banner.as_ref().filter(|p| local_artwork_path(p).is_some())
            && game.banner_url.as_deref() != Some(banner_path.as_str())
        {
            game.banner_url = Some(banner_path.clone());
            changed = true;
        }
    }
    if changed {
        save(root, &games)?;
    }
    Ok(())
}

async fn cache_first_cover(
    directory: &Path,
    game_name: &str,
    candidates: Vec<String>,
    attempted: &mut Vec<String>,
) -> Option<String> {
    for url in candidates {
        if attempted.contains(&url) {
            continue;
        }
        attempted.push(url.clone());
        if let Some(found) = peligames_core::artwork::cache(
            directory.to_path_buf(),
            url,
            Some(game_name.to_string()),
        )
        .await
        .ok()
        .and_then(|saved| peligames_core::artwork::local_path(&saved))
        .map(|p| p.to_string_lossy().into_owned())
        {
            return Some(found);
        }
    }
    None
}

/// Shared store lookup for library recovery and the add/install draft.
/// Public catalogs work without a SteamGridDB key.
pub(crate) async fn named_cover(
    directory: &Path,
    name: &str,
    sgdb_key: Option<&str>,
    attempted: &mut Vec<String>,
) -> Option<String> {
    let name = peligames_core::store_artwork::catalog_title(name);
    let steam = peligames_core::store_artwork::fetch_steam_covers(name).await;
    if let Some(cover) = cache_first_cover(directory, name, steam, attempted).await {
        return Some(cover);
    }
    let stores = peligames_core::store_artwork::fetch_cover_candidates(name).await;
    if let Some(cover) = cache_first_cover(directory, name, stores, attempted).await {
        return Some(cover);
    }
    if let Some(key) = sgdb_key {
        let grids = peligames_core::store_artwork::fetch_steamgriddb_covers(name, key).await;
        return cache_first_cover(directory, name, grids, attempted).await;
    }
    None
}

impl crate::DesktopServices {
    pub fn steamgriddb_api_key(&self) -> Result<Option<String>, String> {
        Ok(peligames_core::config::read_launcher_config_at(self.root())?
            .steamgriddb_api_key
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()))
    }
    pub fn set_steamgriddb_api_key(&self, api_key: &str) -> Result<Option<String>, String> {
        peligames_core::config::save_steamgriddb_api_key_at(self.root(), api_key)
    }
    pub fn save_library_artwork(
        &self,
        updates: &[(String, String, Option<String>, Option<String>)],
    ) -> Result<(), String> {
        save_artwork_paths(self.root(), updates)
    }
    pub fn library_artwork(&self, game: &LibraryGame) -> (Option<String>, Option<String>) {
        let Ok(runtime) = crate::proton::runtime() else {
            return (None, None);
        };
        let directory = peligames_core::paths::layout::join(self.root(), "covers");
        let sgdb_key = self.steamgriddb_api_key().ok().flatten();
        let query_name = crate::banners::search_name(game).to_string();
        runtime.block_on(async {
            let mut attempted = Vec::new();
            let mut cover = game
                .info
                .cover_url
                .as_deref()
                .and_then(local_artwork_path)
                .map(|p| p.to_string_lossy().into_owned());
            if cover.is_none()
                && let Some(url) = game
                    .info
                    .cover_url
                    .as_ref()
                    .filter(|url| url.starts_with("https://"))
            {
                cover = cache_first_cover(&directory, &game.info.name, vec![url.clone()], &mut attempted).await;
            }
            if cover.is_none()
                && let Some(id) = game
                    .info
                    .app_id
                    .as_deref()
                    .filter(|_| game.info.launcher == "Steam")
                    .and_then(|v| v.parse::<u32>().ok())
                    .filter(|id| *id > 0)
            {
                let mut steam_urls = Vec::new();
                if let Some(url) = peligames_core::store_artwork::fetch_steam_assets(&[id])
                    .await
                    .remove(&id)
                {
                    steam_urls.push(url);
                }
                steam_urls.push(format!(
                    "https://steamcdn-a.akamaihd.net/steam/apps/{id}/library_600x900.jpg"
                ));
                cover = cache_first_cover(&directory, &game.info.name, steam_urls, &mut attempted).await;
            }
            if cover.is_none() {
                cover = named_cover(&directory, &query_name, sgdb_key.as_deref(), &mut attempted).await;
            }
            let banner = crate::banners::resolve(self.root(), game).await;
            (cover, banner)
        })
    }
    fn game_logs_dir(&self) -> std::path::PathBuf {
        peligames_core::paths::layout::join(self.root(), "game-logs")
    }
    fn has_registered_game(&self, path: &str) -> Result<bool, String> {
        Ok(self.library()?.into_iter().any(|game| game.id() == path))
    }
    pub fn game_logs(&self, path: &str) -> Result<peligames_core::game_logs::GameLogs, String> {
        if !self.has_registered_game(path)? {
            return Err("Jogo não registrado no PeliGames.".into());
        }
        peligames_core::game_logs::read_at(&self.game_logs_dir(), path)
    }
    pub fn external_game_logs(&self, path: &str) -> Result<peligames_core::game_logs::GameLogs, String> {
        peligames_core::game_logs::read_at(&self.game_logs_dir(), path)
    }
    pub fn game_log_folder(&self, path: &str) -> Result<std::path::PathBuf, String> {
        if !self.has_registered_game(path)? {
            return Err("Jogo não registrado no PeliGames.".into());
        }
        peligames_core::game_logs::folder_at(&self.game_logs_dir(), path)
    }
    pub fn open_game_log_folder(&self, path: &str) -> Result<(), String> {
        let folder = self.game_log_folder(path)?;
        self.open_game_folder(&folder.to_string_lossy())
    }
    pub fn delete_game_logs(&self, path: &str) -> Result<(), String> {
        if !self.has_registered_game(path)? {
            return Err("Jogo não registrado no PeliGames.".into());
        }
        self.delete_saved_game_logs(path)
    }
    pub fn delete_saved_game_logs(&self, path: &str) -> Result<(), String> {
        peligames_core::game_logs::remove_at(
            &self.game_logs_dir(),
            path,
            peligames_core::execution::prefix_in_use,
        )
    }
    pub fn collect_external_logs(
        &self,
        game_name: &str,
        game_dir: &str,
    ) -> Result<std::path::PathBuf, String> {
        peligames_core::game_logs::collect_mod_logs_at(
            &peligames_core::paths::layout::join(self.root(), "mod-logs"),
            game_name,
            Path::new(game_dir),
        )
    }
    pub fn collect_and_open_external_logs(
        &self,
        game_name: &str,
        game_dir: &str,
    ) -> Result<(), String> {
        let folder = self.collect_external_logs(game_name, game_dir)?;
        self.open_game_folder(&folder.to_string_lossy())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn steam_activity_and_favorite_survive_rescan_in_a_private_profile() {
        let root =
            std::env::temp_dir().join(format!("peligames-library-records-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let home = root.join("home");
        let config = home.join(".config/PeliGames");
        let userdata = home.join(".local/share/Steam/userdata/test/config");
        fs::create_dir_all(&userdata).unwrap();
        fs::write(userdata.join("localconfig.vdf"),r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" { "480" { "LastPlayed" "12345678" "Playtime" "599" } } } } } }"#).unwrap();
        let steam = home.join(".local/share/Steam/steamapps");
        let directory = steam.join("common/Example");
        fs::create_dir_all(&directory).unwrap();
        fs::write(steam.join("appmanifest_480.acf"),"\"AppState\"\n{\n\"appid\" \"480\"\n\"name\" \"Example\"\n\"installdir\" \"Example\"\n}").unwrap();
        let info = GameInfo {
            name: "Example".into(),
            path: directory.to_string_lossy().into_owned(),
            app_id: Some("480".into()),
            cover_url: None,
            launcher: "Steam".into(),
        };
        let game = LibraryGame::from_info(info);
        add(&config, game.clone()).unwrap();
        favorite(&config, game.id()).unwrap();
        let games = scan(&home, &config).unwrap();
        assert_eq!(games.len(), 1);
        assert!(games[0].favorite);
        assert_eq!(games[0].minutes, 599);
        assert_eq!(games[0].last_played, 12345678);
        let cached = read(&config).unwrap();
        assert_eq!(cached[0].last_played, 12345678);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn steam_discovery_detects_proton_and_native_linux_platforms() {
        let root = std::env::temp_dir().join(format!(
            "peligames-platform-detect-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let win_dir = root.join("steamapps/common/WinGame");
        let lin_dir = root.join("steamapps/common/LinuxGame");
        fs::create_dir_all(&win_dir).unwrap();
        fs::create_dir_all(&lin_dir).unwrap();
        fs::write(win_dir.join("game.exe"), b"MZfixture").unwrap();
        fs::write(lin_dir.join("game.x86_64"), b"\x7fELFfixture").unwrap();
        assert_eq!(
            detect_game_platform(&win_dir, Some("100"), None).as_deref(),
            Some("proton")
        );
        assert_eq!(
            detect_game_platform(&lin_dir, Some("200"), None).as_deref(),
            Some("native")
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn read_and_discover_resolve_and_preserve_cached_artwork() {
        let root = std::env::temp_dir().join(format!(
            "peligames-cached-artwork-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let config = root.join("config");
        let covers = config.join("cache/covers");
        fs::create_dir_all(&covers).unwrap();
        let cover_url = "https://steamcdn-a.akamaihd.net/steam/apps/480/library_600x900.jpg";
        let hero_url = "https://cdn.cloudflare.steamstatic.com/steam/apps/480/library_hero.jpg";
        fs::write(covers.join("spacewar-cover.identity"), peligames_core::artwork::url_identity(cover_url)).unwrap();
        let cover_file = covers.join("spacewar-cover.jpg");
        fs::write(&cover_file, b"cover").unwrap();
        fs::write(covers.join("spacewar-banner-cover.identity"), peligames_core::artwork::url_identity(hero_url)).unwrap();
        let banner_file = covers.join("spacewar-banner-cover.jpg");
        fs::write(&banner_file, b"banner").unwrap();
        let game = LibraryGame {
            minutes: 10,
            last_played: 100,
            automatic_cover_url: Some(cover_url.into()),
            ..LibraryGame::from_info(GameInfo {
                name: "Spacewar".into(),
                path: root.join("Spacewar").to_string_lossy().into_owned(),
                app_id: Some("480".into()),
                cover_url: Some(cover_url.into()),
                launcher: "Steam".into(),
            })
        };
        add(&config, game).unwrap();
        let loaded = read(&config).unwrap();
        assert_eq!(loaded[0].info.cover_url.as_deref(), Some(cover_file.to_string_lossy().as_ref()));
        assert_eq!(loaded[0].banner_url.as_deref(), Some(banner_file.to_string_lossy().as_ref()));
        let _ = fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod discovery_tests {
    use super::*;
    use crate::{DesktopServices, installation::InstallationRequest};
    fn snapshot(root: &Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
        let mut files = std::collections::BTreeMap::new();
        if let Ok(entries) = fs::read_dir(root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    files.extend(snapshot(&path));
                } else {
                    files.insert(path, fs::read(entry.path()).unwrap());
                }
            }
        }
        files
    }
    #[test]
    fn real_sources_are_read_only_and_distinct_from_the_experimental_home() {
        let root = std::env::temp_dir().join(format!(
            "peligames-discovery-isolation-{}",
            std::process::id()
        ));
        let home = root.join("real-home");
        let source = home.join(".config/PeliGames");
        let target = root.join("experiment/home/.config/PeliGames");
        let steam = home.join(".local/share/Steam/steamapps");
        fs::create_dir_all(steam.join("common/Example Steam")).unwrap();
        fs::write(steam.join("appmanifest_480.acf"),"\"AppState\"\n{\n\"appid\" \"480\"\n\"name\" \"Example Steam\"\n\"installdir\" \"Example Steam\"\n}").unwrap();
        let exe = root.join("external-game.exe");
        fs::write(&exe, b"MZfixture").unwrap();
        let runner = root.join("GE-fixture");
        fs::create_dir_all(&runner).unwrap();
        fs::write(runner.join("proton"), b"#!/bin/sh\nexit 0\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(runner.join("proton"), fs::Permissions::from_mode(0o755)).unwrap();
        let original = DesktopServices::open(source.clone()).unwrap();
        let prefix = root.join("original-game");
        original
            .add_existing_game(InstallationRequest {
                name: "Registered game".into(),
                directory: prefix.to_string_lossy().into_owned(),
                executable: exe.to_string_lossy().into_owned(),
                proton: runner.to_string_lossy().into_owned(),
                cover_url: None,
            })
            .unwrap();
        fs::remove_file(prefix.join("installation.json")).unwrap();
        let source_before = snapshot(&source);
        let steam_before = snapshot(&steam);
        let experimental = DesktopServices::open(target.clone()).unwrap();
        let sources = Sources {
            home: home.clone(),
            peligames_config: source.clone(),
        };
        let result = experimental.discover_library(&sources).unwrap();
        assert!(result.warnings.is_empty(), "{:?}", result.warnings);
        assert!(
            result
                .games
                .iter()
                .any(|g| g.info.launcher == "Steam" && g.info.app_id.as_deref() == Some("480"))
        );
        assert!(
            result
                .games
                .iter()
                .any(|g| g.info.name == "Registered game")
        );
        let registered = result
            .games
            .iter()
            .find(|g| g.info.name == "Registered game")
            .unwrap();
        assert_eq!(registered.executable.as_deref(), exe.to_str());
        assert_eq!(registered.platform.as_deref(), Some("proton"));
        let saved = experimental.library().unwrap();
        assert_eq!(saved.len(), 2);
        assert_eq!(
            saved
                .iter()
                .find(|g| g.info.name == "Registered game")
                .unwrap()
                .executable
                .as_deref(),
            exe.to_str()
        );
        assert!(
            !prefix.join("installation.json").exists(),
            "Discovery must never repair the real portable record"
        );
        assert_eq!(snapshot(&source), source_before);
        assert_eq!(snapshot(&steam), steam_before);
        let steam_game = saved.iter().find(|g| g.info.launcher == "Steam").unwrap();
        favorite(&target, steam_game.id()).unwrap();
        let unavailable = experimental
            .discover_library(&Sources {
                home: root.join("experiment/home"),
                peligames_config: target,
            })
            .unwrap();
        let names: Vec<_> = unavailable.games.iter().map(|g| g.info.name.as_str()).collect();
        assert_eq!(
            names,
            ["Registered game"],
            "Only external games leave the list with their source"
        );
        let restored = experimental.discover_library(&sources).unwrap();
        assert_eq!(restored.games.len(), 2);
        assert!(
            restored.games.iter().any(|g| g.info.launcher == "Steam" && g.favorite),
            "The choices of the user return with the source"
        );
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod artwork_tests {
    use super::*;
    #[test]
    fn local_artwork_handles_encoded_file_urls_and_missing_files() {
        let root =
            std::env::temp_dir().join(format!("peligames-cover-file-url-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("cover space.jpg");
        fs::write(&path, b"fixture").unwrap();
        let url = format!("file://{}", path.to_string_lossy().replace(' ', "%20"));
        assert_eq!(local_artwork_path(&url), Some(path.clone()));
        assert_eq!(
            local_artwork_path(path.to_str().unwrap()),
            Some(path.clone())
        );
        assert!(local_artwork_path("https://cdn2.steamgriddb.com/cover.jpg").is_none());
        fs::remove_file(&path).unwrap();
        assert!(local_artwork_path(&url).is_none());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[ignore = "Manual public-catalog/network smoke check; not an offline test"]
    fn public_steam_recovery_downloads_current_assets_for_legacy_404_urls() {
        let root = std::env::temp_dir().join(format!(
            "peligames-public-artwork-smoke-{}",
            std::process::id()
        ));
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(root.clone());
        let host = crate::DesktopServices::open(root.join("PeliGames")).unwrap();
        for (id, name) in [
            ("331160", "Cars"),
            (
                "32430",
                "Star Wars The Force Unleashed Ultimate Sith Edition",
            ),
        ] {
            let game = LibraryGame::from_info(GameInfo {
                name: name.into(),
                path: format!("/fixture/{id}"),
                app_id: Some(id.into()),
                cover_url: Some(format!(
                    "https://steamcdn-a.akamaihd.net/steam/apps/{id}/library_600x900.jpg"
                )),
                launcher: "Steam".into(),
            });
            let (cover, _) = host.library_artwork(&game);
            let path = std::path::PathBuf::from(
                cover.expect("public Steam metadata must recover the portrait"),
            );
            assert!(path.starts_with(&root));
            let bytes = fs::read(&path).unwrap();
            assert!(
                bytes.starts_with(&[0xff, 0xd8, 0xff])
                    || bytes.starts_with(b"\x89PNG")
                    || bytes.starts_with(b"RIFF")
            );
        }
    }
    #[test]
    fn desktop_services_stores_steamgriddb_key_only_inside_service_root() {
        let root = std::env::temp_dir().join(format!("peligames-desktop-sgdb-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let host = crate::DesktopServices::open(root.clone()).unwrap();
        assert!(host.steamgriddb_api_key().unwrap().is_none());
        assert_eq!(
            host.set_steamgriddb_api_key("  test-key-123  ").unwrap().as_deref(),
            Some("test-key-123")
        );
        assert_eq!(
            host.steamgriddb_api_key().unwrap().as_deref(),
            Some("test-key-123")
        );
        assert!(host.set_steamgriddb_api_key("").unwrap().is_none());
        assert!(host.steamgriddb_api_key().unwrap().is_none());
        let _ = fs::remove_dir_all(&root);
    }
    #[test]
    fn desktop_services_reads_and_deletes_game_logs_only_inside_service_root() {
        let root = std::env::temp_dir().join(format!("peligames-desktop-logs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let host = crate::DesktopServices::open(root.clone()).unwrap();
        let game = LibraryGame::from_info(GameInfo {
            name: "Log Game".into(),
            path: root.join("log-game").to_string_lossy().into_owned(),
            app_id: None,
            cover_url: None,
            launcher: "PeliGames".into(),
        });
        host.add_library_entry(game.clone()).unwrap();
        assert_eq!(
            host.game_logs(game.id()).unwrap(),
            peligames_core::game_logs::GameLogs::default()
        );
        let base = host.game_logs_dir();
        let log_root = peligames_core::game_logs::prepare_root_at(
            &base,
            game.id(),
            &game.info.name,
            Path::new("/game/game.exe"),
            Path::new("/game/prefix"),
        )
        .unwrap();
        let current = peligames_core::game_logs::rotate_at(&log_root).unwrap();
        fs::write(current.join("execution.log"), "[INFO] booted").unwrap();
        assert!(host.game_logs(game.id()).unwrap().current.contains("booted"));
        assert_eq!(host.game_log_folder(game.id()).unwrap(), log_root);
        host.delete_game_logs(game.id()).unwrap();
        assert!(!log_root.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn cached_symlink_duplicates_collapse_while_distinct_peligames_copies_stay_separate() {
        let root = std::env::temp_dir().join(format!(
            "peligames-library-dedup-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let home = root.join("home");
        let config = home.join(".config/PeliGames");
        let real_steam = home.join(".local/share/Steam");
        let common_game = real_steam.join("steamapps/common/Lossless Scaling");
        fs::create_dir_all(real_steam.join("config")).unwrap();
        fs::create_dir_all(&common_game).unwrap();
        fs::write(
            real_steam.join("config/libraryfolders.vdf"),
            format!(
                "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
                real_steam.display()
            ),
        )
        .unwrap();
        fs::write(
            real_steam.join("steamapps/appmanifest_993090.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"993090\"\n\t\"name\"\t\t\"Lossless Scaling\"\n\t\"installdir\"\t\t\"Lossless Scaling\"\n}\n",
        )
        .unwrap();
        fs::create_dir_all(home.join(".steam")).unwrap();
        std::os::unix::fs::symlink(&real_steam, home.join(".steam/steam")).unwrap();
        std::os::unix::fs::symlink(&real_steam, home.join(".steam/root")).unwrap();

        let alias_root_game = LibraryGame {
            favorite: true,
            minutes: 42,
            last_played: 1000,
            ..LibraryGame::from_info(GameInfo {
                name: "Lossless Scaling".into(),
                path: home
                    .join(".steam/root/steamapps/common/Lossless Scaling")
                    .to_string_lossy()
                    .into_owned(),
                app_id: Some("993090".into()),
                cover_url: None,
                launcher: "Steam".into(),
            })
        };
        let alias_steam_game = LibraryGame {
            info: GameInfo {
                path: home
                    .join(".steam/steam/steamapps/common/Lossless Scaling")
                    .to_string_lossy()
                    .into_owned(),
                ..alias_root_game.info.clone()
            },
            favorite: false,
            minutes: 10,
            last_played: 500,
            ..alias_root_game.clone()
        };
        let canonical_game = LibraryGame {
            info: GameInfo {
                path: common_game.to_string_lossy().into_owned(),
                ..alias_root_game.info.clone()
            },
            favorite: false,
            minutes: 0,
            last_played: 0,
            ..alias_root_game.clone()
        };
        let copy_a_dir = root.join("games/Copy A");
        let copy_b_dir = root.join("games/Copy B");
        fs::create_dir_all(&copy_a_dir).unwrap();
        fs::create_dir_all(&copy_b_dir).unwrap();
        let copy_a = LibraryGame::from_info(GameInfo {
            name: "Same Title".into(),
            path: copy_a_dir.to_string_lossy().into_owned(),
            app_id: None,
            cover_url: None,
            launcher: "PeliGames".into(),
        });
        let copy_b = LibraryGame {
            info: GameInfo {
                path: copy_b_dir.to_string_lossy().into_owned(),
                ..copy_a.info.clone()
            },
            ..copy_a.clone()
        };

        // Pre-seed cache with stale symlink duplicates ordered before the canonical entry.
        save(
            &config,
            &[alias_root_game, alias_steam_game, canonical_game, copy_a, copy_b],
        )
        .unwrap();

        let from_read = read(&config).unwrap();
        assert_eq!(from_read.len(), 3);
        let steam = from_read
            .iter()
            .find(|g| g.info.launcher == "Steam")
            .unwrap();
        assert_eq!(steam.info.path, common_game.to_string_lossy());
        assert!(steam.favorite);
        assert_eq!(steam.minutes, 42);
        assert_eq!(steam.last_played, 1000);

        let from_scan = scan(&home, &config).unwrap();
        assert_eq!(from_scan.len(), 3);
        assert_eq!(
            from_scan
                .iter()
                .filter(|g| g.info.launcher == "Steam")
                .count(),
            1
        );
        assert_eq!(
            from_scan
                .iter()
                .filter(|g| g.info.launcher == "PeliGames")
                .count(),
            2
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn discovers_external_launchers_with_activity_metadata_and_launch_readiness() {
        let root = std::env::temp_dir().join(format!(
            "peligames-desktop-external-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let home = root.join("home");
        let config = root.join("config");
        fs::create_dir_all(&config).unwrap();

        let steam_dir = home.join(".local/share/Steam/steamapps/common/SharedGame");
        fs::create_dir_all(&steam_dir).unwrap();
        fs::write(steam_dir.join("game.exe"), b"MZ").unwrap();
        fs::write(
            home.join(".local/share/Steam/steamapps/appmanifest_777.acf"),
            "\"appid\" \"777\"\n\"name\" \"Shared Game\"\n\"installdir\" \"SharedGame\"",
        )
        .unwrap();

        // Heroic GOG game + Heroic Sideload sharing Steam folder stay separate by launcher.
        let heroic_cfg = home.join(".config/heroic");
        let gog_dir = home.join("Games/FNV");
        fs::create_dir_all(&gog_dir).unwrap();
        fs::write(gog_dir.join("FalloutNV.exe"), b"MZ").unwrap();
        let gog_pfx = home.join("Prefixes/FNV");
        fs::create_dir_all(gog_pfx.join("pfx")).unwrap();
        fs::create_dir_all(heroic_cfg.join("gog_store")).unwrap();
        fs::write(
            heroic_cfg.join("gog_store/installed.json"),
            format!(
                r#"{{"installed":[{{"appName":"1454587428","install_path":"{}","platform":"windows"}}]}}"#,
                gog_dir.display()
            ),
        )
        .unwrap();
        fs::create_dir_all(heroic_cfg.join("store_cache")).unwrap();
        fs::write(
            heroic_cfg.join("store_cache/gog_library.json"),
            r#"{"games":[{"app_name":"1454587428","title":"Fallout New Vegas"}]}"#,
        )
        .unwrap();
        fs::create_dir_all(heroic_cfg.join("GamesConfig")).unwrap();
        fs::write(
            heroic_cfg.join("GamesConfig/1454587428.json"),
            format!(r#"{{"1454587428":{{"winePrefix":"{}"}}}}"#, gog_pfx.display()),
        )
        .unwrap();
        fs::create_dir_all(heroic_cfg.join("store")).unwrap();
        fs::write(
            heroic_cfg.join("store/timestamp.json"),
            r#"{"1454587428":{"firstPlayed":"2026-10-01T10:00:00Z","lastPlayed":"2026-10-02T12:00:00Z","totalPlayed":95}}"#,
        )
        .unwrap();
        fs::create_dir_all(heroic_cfg.join("sideload_apps")).unwrap();
        fs::write(
            heroic_cfg.join("sideload_apps/library.json"),
            format!(
                r#"{{"games":[{{"app_name":"side1","title":"Shared Game","folder_name":"{}","platform":"windows","is_installed":true}}]}}"#,
                steam_dir.display()
            ),
        )
        .unwrap();

        // Epic Games EGLv2 + Epic playtime journal
        let epic_root = home.join(".local/share/com.epicgames.eglv2");
        let fez_dir = home.join("Games/Fez");
        fs::create_dir_all(&fez_dir).unwrap();
        fs::write(fez_dir.join("Fez.exe"), b"MZ").unwrap();
        fs::create_dir_all(epic_root.join("cache/prod")).unwrap();
        fs::create_dir_all(epic_root.join("playtime")).unwrap();
        fs::write(
            epic_root.join("installations.jsonl"),
            serde_json::json!({
                "installationId": "fez1",
                "complete": true,
                "namespace": "41f4",
                "itemId": "7a70",
                "artifactId": "Bluebird",
                "platform": "Windows",
                "dir": fez_dir,
                "launchExecutable": "Fez.exe"
            })
            .to_string(),
        )
        .unwrap();
        fs::write(
            epic_root.join("cache/prod/catalog-cache.json"),
            r#"{"items":{"7a70":{"item":{"title":"Fez"}}}}"#,
        )
        .unwrap();
        fs::write(
            epic_root.join("playtime/journal.json"),
            r#"{"acc":{"Bluebird":[{"start":"2026-10-16T10:00:00Z","end":"2026-10-16T10:45:00Z"}]}}"#,
        )
        .unwrap();

        // Lutris YAML + pga.db with activity
        let lutris_dir = home.join("Games/CelesteLutris");
        fs::create_dir_all(&lutris_dir).unwrap();
        fs::write(lutris_dir.join("Celeste"), b"\x7fELF").unwrap();
        fs::create_dir_all(home.join(".local/share/lutris/games")).unwrap();
        fs::write(
            home.join(".local/share/lutris/games/celeste-123.yml"),
            format!("runner: linux\ngame:\n  exe: {}\n", lutris_dir.join("Celeste").display()),
        )
        .unwrap();
        {
            let db_path = home.join(".local/share/lutris/pga.db");
            let status = std::process::Command::new("python3")
                .args([
                    "-c",
                    "import sqlite3, sys; c = sqlite3.connect(sys.argv[1]); c.execute('CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, configpath TEXT, installed INTEGER, lastplayed REAL, playtime REAL)'); c.execute(\"INSERT INTO games (id, name, configpath, installed, lastplayed, playtime) VALUES (9, 'Celeste', 'celeste-123', 1, 1700000000, 2.5)\"); c.commit()",
                ])
                .arg(&db_path)
                .status()
                .unwrap();
            assert!(status.success());
        }

        let games = scan(&home, &config).unwrap();
        let fnv = games
            .iter()
            .find(|g| g.info.launcher == "Heroic" && g.info.name == "Fallout New Vegas")
            .expect("Heroic GOG discovered");
        assert_eq!(fnv.minutes, 95);
        assert!(fnv.last_played > 0);
        assert_eq!(fnv.platform.as_deref(), Some("proton"));
        assert!(fnv.is_launchable());

        let fez = games
            .iter()
            .find(|g| g.info.launcher == "Epic Games")
            .expect("Epic Games discovered");
        assert_eq!(fez.minutes, 45);
        assert!(fez.last_played > 0);
        assert!(fez.is_launchable());

        let celeste = games
            .iter()
            .find(|g| g.info.launcher == "Lutris")
            .expect("Lutris discovered");
        assert_eq!(celeste.info.name, "Celeste");
        assert_eq!(celeste.minutes, 150);
        assert_eq!(celeste.last_played, 1700000000);
        assert_eq!(celeste.platform.as_deref(), Some("native"));
        assert!(celeste.is_launchable());

        // Steam + Heroic Sideload sharing the same directory remain independent entries.
        assert!(games.iter().any(|g| g.info.launcher == "Steam" && g.info.name == "Shared Game"));
        assert!(games.iter().any(|g| g.info.launcher == "Heroic" && g.info.name == "Shared Game"));

        // DesktopServices metadata & Steam-only release_date guard
        let services = crate::DesktopServices::open(config.clone()).unwrap();
        let meta = services
            .game_metadata(
                &Sources {
                    home: home.clone(),
                    peligames_config: config.clone(),
                },
                fnv,
            )
            .unwrap();
        assert_eq!(meta.prefix.as_deref(), fnv.prefix.as_deref());
        assert_eq!(meta.directory.as_deref(), fnv.directory.as_deref());
        assert_eq!(services.game_release_date(fnv).unwrap(), None);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn epic_flatpak_games_keep_their_own_entry_and_playtime() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let config = root.path().join("config");
        for (data, folder, end) in [
            (".local/share/com.epicgames.eglv2", "Native", "10:20:00"),
            (
                ".var/app/com.epicgames.launcher/data/com.epicgames.eglv2",
                "Flatpak",
                "10:45:00",
            ),
        ] {
            let data = home.join(data);
            let game = home.join("Games").join(folder);
            fs::create_dir_all(&game).unwrap();
            fs::write(game.join("Game.exe"), b"MZ").unwrap();
            fs::create_dir_all(data.join("playtime")).unwrap();
            fs::write(
                data.join("installations.jsonl"),
                serde_json::json!({
                    "installationId": "one",
                    "complete": true,
                    "namespace": "space",
                    "itemId": "item",
                    "artifactId": "artifact",
                    "platform": "Windows",
                    "dir": game,
                    "launchExecutable": "Game.exe"
                })
                .to_string(),
            )
            .unwrap();
            fs::write(
                data.join("playtime/journal.json"),
                format!(
                    r#"{{"acc":{{"artifact":[{{"start":"2026-10-16T10:00:00Z","end":"2026-10-16T{end}Z"}}]}}}}"#
                ),
            )
            .unwrap();
        }
        // The second scan reads the saved index back.
        for _ in 0..2 {
            let mut found: Vec<_> = scan(&home, &config)
                .unwrap()
                .into_iter()
                .map(|game| (game.info.name.clone(), game.flatpak, game.minutes, game.is_launchable()))
                .collect();
            found.sort();
            assert_eq!(
                found,
                [("Flatpak".into(), true, 45, true), ("Native".into(), false, 20, true)]
            );
        }
    }
}
