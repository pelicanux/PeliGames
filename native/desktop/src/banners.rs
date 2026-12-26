//! Banner lookup follows gameBanners.ts, independent of the installing launcher.
use crate::{
    DesktopServices,
    library::{LibraryGame, local_artwork_path},
};
use std::path::Path;

pub(crate) fn search_name(game: &LibraryGame) -> &str {
    let name = game.info.name.trim();
    for separator in [" — ", " – "] {
        if let Some(name) = name.strip_suffix(&format!("{separator}{}", game.info.launcher)) {
            return name.trim();
        }
    }
    name
}
fn valid_id(value: &str) -> bool {
    value.starts_with(|c: char| c.is_ascii_digit() && c != '0')
        && value.bytes().all(|c| c.is_ascii_digit())
}
fn steam_id(game: &LibraryGame) -> Option<String> {
    if game.info.launcher == "Steam" {
        if let Some(id) = game.info.app_id.as_deref().filter(|id| valid_id(id)) {
            return Some(id.to_owned());
        }
    }
    for source in [&game.automatic_cover_url, &game.info.cover_url]
        .into_iter()
        .flatten()
    {
        let Some((host, path)) = source
            .strip_prefix("https://")
            .and_then(|s| s.split_once('/'))
        else {
            continue;
        };
        if !["steamstatic.com", "steamcdn-a.akamaihd.net"]
            .iter()
            .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")))
        {
            continue;
        }
        let parts: Vec<_> = path.split('/').collect();
        for group in parts.windows(3) {
            if group[0] == "steam" && group[1] == "apps" && valid_id(group[2]) {
                return Some(group[2].to_owned());
            }
        }
    }
    None
}
fn horizontal(path: &Path) -> bool {
    image::ImageReader::open(path)
        .ok()
        .and_then(|r| r.with_guessed_format().ok())
        .and_then(|r| r.into_dimensions().ok())
        .is_some_and(|(w, h)| h > 0 && w as f64 > h as f64 * 1.3)
}
async fn accept(root: &Path, game: &LibraryGame, url: String) -> Option<String> {
    let directory = peligames_core::paths::layout::join(root, "covers");
    let saved =
        peligames_core::artwork::cache(directory, url, Some(format!("{}-banner", game.info.name)))
            .await
            .ok()?;
    let path = peligames_core::artwork::local_path(&saved)?;
    horizontal(&path).then(|| path.to_string_lossy().into_owned())
}
pub(crate) async fn resolve(root: &Path, game: &LibraryGame) -> Option<String> {
    if let Some(path) = game
        .banner_url
        .as_deref()
        .and_then(local_artwork_path)
        .filter(|p| horizontal(p))
    {
        return Some(path.to_string_lossy().into_owned());
    }
    let id = steam_id(game);
    if let Some(id) = &id {
        if let Some(found) = accept(
            root,
            game,
            format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/library_hero.jpg"),
        )
        .await
        {
            return Some(found);
        }
    }
    let urls = peligames_core::store_artwork::fetch_steam_banners(search_name(game), id.as_deref())
        .await?;
    for url in urls {
        if let Some(found) = accept(root, game, url).await {
            return Some(found);
        }
    }
    None
}
impl DesktopServices {
    pub fn game_banner(&self, game: &LibraryGame) -> Option<String> {
        crate::proton::runtime()
            .ok()?
            .block_on(resolve(self.root(), game))
    }
}

#[cfg(test)]
mod tests {
    use super::{horizontal, search_name, steam_id};
    use crate::{GameInfo, library::LibraryGame};
    fn game(launcher: &str, name: &str) -> LibraryGame {
        LibraryGame::from_info(GameInfo {
            launcher: launcher.into(),
            name: name.into(),
            path: "/fixture".into(),
            app_id: None,
            cover_url: None,
        })
    }
    #[test]
    fn non_steam_games_search_their_title_without_using_other_store_ids() {
        let mut g = game("Epic Games", "Game Special Edition — Epic Games");
        g.info.app_id = Some("12345".into());
        assert_eq!(search_name(&g), "Game Special Edition");
        assert_eq!(steam_id(&g), None);
        g.info.cover_url =
            Some("https://shared.akamai.steamstatic.com/steam/apps/480/library_600x900.jpg".into());
        assert_eq!(steam_id(&g).as_deref(), Some("480"));
        g.info.cover_url =
            Some("https://steamstatic.com.evil.invalid/steam/apps/480/cover.jpg".into());
        assert_eq!(steam_id(&g), None);
        g.info.launcher = "Steam".into();
        assert_eq!(steam_id(&g).as_deref(), Some("12345"));
    }
    #[test]
    fn portrait_and_missing_images_are_not_banner_results() {
        let root = std::env::temp_dir().join(format!(
            "peligames-banner-validation-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(root.clone());
        let file = root.join("image.png");
        assert!(!horizontal(&file));
        image::RgbaImage::new(60, 90).save(&file).unwrap();
        assert!(!horizontal(&file));
        image::RgbaImage::new(180, 60).save(&file).unwrap();
        assert!(horizontal(&file));
    }
}
