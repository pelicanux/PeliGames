//! Games of OpenBattlenet, the native client: its settings name the folder of each product it
//! installed. It keeps the Proton of its games, one prefix for each.
use super::{DiscoveredExternalGame, existing_dir, launcher_identity, read_json};
use crate::battle_net;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// How the library calls it.
pub const BATTLE_NET: &str = "Battle.net";

pub fn openbattlenet(home: &Path) -> Vec<DiscoveredExternalGame> {
    let settings = read_json(&home.join(".config/openbnet/settings.json")).unwrap_or_default();
    let installs = settings["installs"].as_object().into_iter().flatten();
    let mut games: Vec<DiscoveredExternalGame> = Vec::new();
    for (product, root) in installs {
        let Some(root) = root.as_str().map(Path::new).filter(|root| root.is_absolute()) else {
            continue;
        };
        if !battle_net::is_product(product) || !holds_files(root) {
            continue;
        }
        let folder = shared_folder(root, product).unwrap_or_else(|| root.into());
        let path = folder.to_string_lossy().into_owned();
        // An expansion has the files of its game.
        if games.iter().any(|game| game.path == path) {
            continue;
        }
        let name = battle_net::title(product).map(str::to_owned).or_else(|| {
            root.file_name().map(|name| name.to_string_lossy().into_owned())
        });
        games.push(DiscoveredExternalGame {
            name: name.unwrap_or_else(|| product.clone()),
            directory: path.clone(),
            path,
            launcher: BATTLE_NET.into(),
            app_id: Some(product.clone()),
            cover_url: None,
            native_linux: false,
            prefix: prefix(home, product),
            proton: None,
            executable: None,
            external_id: launcher_identity(BATTLE_NET, product, None, false),
            external_store: None,
            flatpak: false,
        });
    }
    games
}

fn holds_files(root: &Path) -> bool {
    fs::read_dir(root).is_ok_and(|mut entries| entries.next().is_some())
}

/// The versions of World of Warcraft share a folder, each in one of its own there.
fn shared_folder(root: &Path, product: &str) -> Option<PathBuf> {
    fs::read_dir(root).ok()?.flatten().map(|entry| entry.path()).find(|folder| {
        fs::read_to_string(folder.join(".flavor.info"))
            .is_ok_and(|text| text.lines().nth(1).map(str::trim) == Some(product))
    })
}

/// `<product>-<name of the game>`, made when the game first starts.
fn prefix(home: &Path, product: &str) -> Option<String> {
    let start = format!("{}-", product.to_ascii_lowercase());
    fs::read_dir(home.join("Games/openbattlenet"))
        .ok()?
        .flatten()
        .find(|entry| entry.file_name().to_string_lossy().starts_with(&start))
        .and_then(|entry| existing_dir(&entry.path().to_string_lossy()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::external_launchers::{LaunchTarget, base_invocation, is_launchable, scan};

    #[test]
    fn lists_what_is_installed_and_starts_it_by_its_product() {
        let home = std::env::temp_dir().join(format!("peligames-openbnet-{}", uuid::Uuid::new_v4()));
        let games = home.join("Games");
        fs::create_dir_all(games.join("D2R")).unwrap();
        fs::write(games.join("D2R/D2R.exe"), "MZ").unwrap();
        for (folder, product) in [("_retail_", "wow"), ("_classic_", "wow_classic")] {
            fs::create_dir_all(games.join("WoW").join(folder)).unwrap();
            fs::write(
                games.join("WoW").join(folder).join(".flavor.info"),
                format!("Product Flavor!STRING:0\n{product}\n"),
            )
            .unwrap();
        }
        fs::create_dir_all(games.join("Empty")).unwrap();
        fs::create_dir_all(games.join("openbattlenet/osi-diablo-ii-resurrected")).unwrap();
        fs::create_dir_all(home.join(".config/openbnet")).unwrap();
        let settings = serde_json::json!({"installs": {
            "osi": games.join("D2R"), "wow": games.join("WoW"), "wow_classic": games.join("WoW"),
            "newgame": games.join("D2R/../D2R"), "pro": games.join("Empty"),
            "s2": games.join("Removed"), "bad code": games.join("D2R"),
        }});
        fs::write(home.join(".config/openbnet/settings.json"), settings.to_string()).unwrap();

        let found = scan(&home);
        let mut names: Vec<_> = found.iter().map(|game| game.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            ["D2R", "Diablo II: Resurrected", "World of Warcraft", "World of Warcraft Classic"]
        );
        let d2r = found.iter().find(|game| game.app_id.as_deref() == Some("osi")).unwrap();
        assert_eq!(d2r.launcher, BATTLE_NET);
        assert!(d2r.prefix.as_deref().unwrap().ends_with("osi-diablo-ii-resurrected"));
        let wow = found.iter().find(|game| game.app_id.as_deref() == Some("wow")).unwrap();
        assert!(wow.path.ends_with("WoW/_retail_"));

        assert!(is_launchable(BATTLE_NET, Some("osi"), None, &d2r.name));
        assert!(!is_launchable(BATTLE_NET, Some("--help"), None, &d2r.name));
        let target = |app_id| LaunchTarget { launcher: BATTLE_NET, app_id, ..Default::default() };
        assert_eq!(
            base_invocation(&home, &target(Some("osi")), &[]).unwrap(),
            ("openbattlenet".into(), vec!["--play".into(), "osi".into()])
        );
        assert!(base_invocation(&home, &target(Some("--help")), &[]).is_err());
        assert!(base_invocation(&home, &target(Some("osi")), &["-w".into()]).is_err());
        fs::remove_dir_all(home).unwrap();
    }
}
