//! Narrow per-game Proton adapters. Discovery and executable/prefix settings stay read-only.
use crate::external_launchers::DiscoveredExternalGame as ExternalGame;
use saphyr::{LoadableYamlNode, ScalarOwned, Yaml, YamlEmitter, YamlOwned};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) fn read(path: &Path) -> Result<String, String> {
    let metadata = fs::metadata(path)
        .map_err(|_| format!("Configuração não encontrada: {}", path.display()))?;
    if !metadata.is_file() || metadata.len() > 4 * 1024 * 1024 {
        return Err("Configuração externa inválida ou grande demais.".into());
    }
    fs::read_to_string(path).map_err(|_| "Não foi possível ler a configuração do launcher.".into())
}

pub(super) fn save(path: &Path, before: &str, after: &str) -> Result<(), String> {
    if before == after {
        return Ok(());
    }
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    let parent = path.parent().ok_or("Configuração sem diretório.")?;
    let backups = parent.join(".peligames-backups");
    if backups.is_symlink() {
        return Err("Diretório de backup não pode ser um link simbólico.".into());
    }
    fs::create_dir_all(&backups).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&backups, fs::Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?;
    }
    // `config-vdf-<date>.bak`, reserved empty by the allocator.
    let backup = crate::paths::names::dated(
        &backups,
        &path.file_name().unwrap().to_string_lossy(),
        Some("bak"),
    )?;
    let temporary = parent.join(format!(".peligames-{}.part", uuid::Uuid::new_v4()));
    let result = (|| {
        use std::{io::Write, os::unix::fs::OpenOptionsExt};
        let mut backup_file = fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&backup)
            .map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            backup_file
                .set_permissions(fs::Permissions::from_mode(0o600))
                .map_err(|e| e.to_string())?;
        }
        backup_file
            .write_all(before.as_bytes())
            .map_err(|e| e.to_string())?;
        backup_file.sync_all().map_err(|e| e.to_string())?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|e| e.to_string())?;
        file.set_permissions(
            fs::metadata(&path)
                .map_err(|e| e.to_string())?
                .permissions(),
        )
        .map_err(|e| e.to_string())?;
        file.write_all(after.as_bytes())
            .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        if read(&path)? != before {
            return Err(
                "O launcher alterou a configuração durante a operação. Feche-o e tente novamente."
                    .into(),
            );
        }
        fs::rename(&temporary, &path).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

fn safe_id(value: &str) -> Result<&str, String> {
    if value.is_empty()
        || value.len() > 200
        || value.contains(['/', '\\', '\0'])
        || value == "."
        || value == ".."
    {
        return Err("Identificação do jogo inválida.".into());
    }
    Ok(value)
}

fn yaml_set(document: &mut YamlOwned, path: &[&str], value: YamlOwned) -> Result<(), String> {
    let map = document
        .as_mapping_mut()
        .ok_or("Configuração YAML deve ser um mapa.")?;
    let key = YamlOwned::Value(ScalarOwned::String(path[0].into()));
    if path.len() == 1 {
        map.insert(key, value);
        return Ok(());
    }
    if !map.contains_key(&key) {
        map.insert(key.clone(), YamlOwned::Mapping(Default::default()));
    }
    yaml_set(map.get_mut(&key).unwrap(), &path[1..], value)
}
fn yaml_string(value: &str) -> YamlOwned {
    YamlOwned::Value(ScalarOwned::String(value.into()))
}
fn yaml_update(path: &Path, changes: &[(&[&str], String)]) -> Result<(), String> {
    let before = read(path)?;
    let mut documents =
        YamlOwned::load_from_str(&before).map_err(|_| "Configuração YAML inválida.")?;
    if documents.len() != 1 {
        return Err("A configuração deve conter um único documento YAML.".into());
    }
    for (keys, value) in changes {
        yaml_set(&mut documents[0], keys, yaml_string(value))?;
    }
    let mut after = String::new();
    YamlEmitter::new(&mut after)
        .dump(&Yaml::from(&documents[0]))
        .map_err(|e| e.to_string())?;
    after.push('\n');
    save(path, &before, &after)
}

/// The only configuration file of a Lutris game.
fn lutris_config(home: &Path, game: &ExternalGame, id: &str) -> Result<PathBuf, String> {
    let data = if game.flatpak {
        home.join(".var/app/net.lutris.Lutris/data/lutris")
    } else {
        home.join(".local/share/lutris")
    };
    let database = crate::external_launchers::lutris_ids(home, game.flatpak);
    let configs: Vec<_> = database
        .iter()
        .filter(|(_, (game_id, _))| game_id == id)
        .map(|(file, _)| file)
        .collect();
    if configs.len() != 1 {
        return Err(
            "Não foi possível identificar a configuração única do jogo Lutris.".into(),
        );
    }
    let stem = safe_id(configs[0])?;
    let config_dir = if game.flatpak {
        home.join(".var/app/net.lutris.Lutris/config/lutris/games")
    } else {
        home.join(".config/lutris/games")
    };
    let candidates = [
        data.join("games").join(format!("{stem}.yml")),
        config_dir.join(format!("{stem}.yml")),
    ];
    let mut existing = candidates.into_iter().filter(|p| p.is_file());
    match (existing.next(), existing.next()) {
        (Some(config), None) => Ok(config),
        _ => Err("Configuração Lutris ausente ou ambígua.".into()),
    }
}

fn game_id(game: &ExternalGame) -> Result<&str, String> {
    safe_id(
        game.app_id
            .as_deref()
            .ok_or("Identificação do jogo ausente.")?,
    )
}

/// The UMU a Lutris game needs to run `proton`; none for Wine. It may be downloaded.
pub(super) fn lutris_umu_with(
    home: &Path,
    root: &Path,
    game: &ExternalGame,
    proton: &str,
    resolve: impl FnOnce(&Path, &Path) -> Result<PathBuf, String>,
) -> Result<Option<PathBuf>, String> {
    let runner = crate::installation_validation::validate_proton(proton)?;
    if crate::installation_validation::native_wine(&runner).is_some() {
        return Ok(None);
    }
    // Do not download anything for a game that cannot be configured.
    lutris_config(home, game, game_id(game)?)?;
    resolve(&crate::paths::layout::join(root, "runners/umu"), home).map(Some)
}

// Valve KeyValues text subset, including comments and escaped quotes. Reject
// unsupported/ambiguous input instead of rewriting a partially parsed config.
pub(super) fn apply_in(
    home: &Path,
    game: &ExternalGame,
    proton: &Path,
    umu: Option<&Path>,
) -> Result<(), String> {
    let id = game_id(game)?;
    match game.launcher.as_str() {
        "Heroic" => {
            let base = if game.flatpak {
                home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic")
            } else {
                home.join(".config/heroic")
            };
            let path = base.join("GamesConfig").join(format!("{id}.json"));
            let before = read(&path)?;
            let mut config: Value =
                serde_json::from_str(&before).map_err(|_| "Configuração Heroic inválida.")?;
            let settings = config
                .get_mut(id)
                .and_then(Value::as_object_mut)
                .ok_or("Configuração deste jogo Heroic indisponível.")?;
            let wine = crate::installation_validation::native_wine(proton);
            settings.insert("wineVersion".into(),json!({"bin":wine.clone().unwrap_or_else(||proton.join("proton")),"name":proton.file_name().unwrap().to_string_lossy(),"type":if wine.is_some() {"wine"} else {"proton"}}));
            // UMU is the supported backend for the selected standalone Proton.
            settings.insert("disableUMU".into(), Value::Bool(wine.is_some()));
            save(
                &path,
                &before,
                &serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?,
            )
        }
        "Faugus" => {
            let path = if game.flatpak {
                home.join(
                    ".var/app/io.github.Faugus.faugus-launcher/data/faugus-launcher/games.json",
                )
            } else {
                home.join(".local/share/faugus-launcher/games.json")
            };
            let before = read(&path)?;
            let mut games: Value =
                serde_json::from_str(&before).map_err(|_| "Configuração Faugus inválida.")?;
            let game = games
                .as_array_mut()
                .ok_or("Catálogo Faugus inválido.")?
                .iter_mut()
                .find(|g| g["gameid"] == id)
                .ok_or("Jogo Faugus não encontrado.")?;
            game.as_object_mut().ok_or("Jogo Faugus inválido.")?.insert(
                "runner".into(),
                Value::String(proton.to_string_lossy().into_owned()),
            );
            save(
                &path,
                &before,
                &serde_json::to_string_pretty(&games).map_err(|e| e.to_string())?,
            )
        }
        "Lutris" => {
            let config = lutris_config(home, game, id)?;
            if let Some(wine) = crate::installation_validation::native_wine(proton) {
                return yaml_update(
                    &config,
                    &[
                        (&["wine", "version"], "custom".into()),
                        (
                            &["wine", "custom_wine_path"],
                            wine.to_string_lossy().into_owned(),
                        ),
                        (&["system", "env", "PROTONPATH"], String::new()),
                    ],
                );
            }
            let umu = umu.ok_or("UMU indisponível para este Proton.")?;
            yaml_update(
                &config,
                &[
                    (&["wine", "version"], "custom".into()),
                    (
                        &["wine", "custom_wine_path"],
                        umu.to_string_lossy().into_owned(),
                    ),
                    (
                        &["system", "env", "PROTONPATH"],
                        proton.to_string_lossy().into_owned(),
                    ),
                ],
            )
        }
        "Bottles" => {
            // A bottle shares its runner and prefix across all its programs.
            // Do not silently change unrelated programs through a per-game control.
            Err("O Bottles compartilha o runner entre os programas da mesma bottle. Altere essa versão no Bottles para não afetar outros jogos por uma configuração individual.".into())
        }
        _ => Err("Launcher não suporta seleção de Proton por esta integração.".into()),
    }
}
