//! Disposable draft artwork. Only a successful registration promotes it to the library cache.
use super::*;
pub use peligames_core::store_artwork::suggestions::GameSuggestion;
use peligames_core::store_artwork::suggestions;

#[derive(Debug)]
pub struct DraftArtwork {
    directory: tempfile::TempDir,
}
impl DraftArtwork {
    pub fn new() -> Result<Self, String> {
        tempfile::Builder::new()
            .prefix("peligames-installation-artwork-")
            .tempdir()
            .map(|directory| Self { directory })
            .map_err(|e| e.to_string())
    }
    pub(crate) fn root(&self) -> &Path {
        self.directory.path()
    }
    fn promote(
        &self,
        destination: PathBuf,
        source: Option<&str>,
        label: &str,
    ) -> Result<Option<String>, String> {
        let Some(path) = source.and_then(crate::library::local_artwork_path) else {
            return Ok(None);
        };
        let path = path.canonicalize().map_err(|e| e.to_string())?;
        let owned = self.root().canonicalize().map_err(|e| e.to_string())?;
        if !path.starts_with(owned) {
            return Err("Artwork does not belong to this installation draft".into());
        }
        peligames_core::artwork::import_local(destination, &path, label).map(Some)
    }
}
impl DesktopServices {
    pub fn installation_cover(
        &self,
        name: &str,
        draft: &DraftArtwork,
    ) -> Result<Option<String>, String> {
        if name.trim().is_empty() {
            return Ok(None);
        }
        let directory = paths::layout::join(draft.root(), "covers");
        let key = self.steamgriddb_api_key()?;
        Ok(
            crate::proton::runtime()?.block_on(crate::library::named_cover(
                &directory,
                name.trim(),
                key.as_deref(),
                &mut Vec::new(),
            )),
        )
    }
    /// Games whose names complete `typed`. Fails only when no store answers.
    pub fn suggest_games(&self, typed: &str) -> Result<Vec<GameSuggestion>, String> {
        crate::proton::runtime()?.block_on(suggestions::search(typed))
    }
    /// The local path of the cover, which can then be the one of the installation.
    pub fn suggested_cover(&self, game: &GameSuggestion, draft: &DraftArtwork) -> Option<String> {
        let directory = paths::layout::join(draft.root(), "covers");
        let url = game.cover.clone()?;
        let saved = crate::proton::runtime().ok()?.block_on(peligames_core::artwork::cache(
            directory,
            url,
            Some(game.title.clone()),
        ));
        let path = peligames_core::artwork::local_path(&saved.ok()?)?;
        Some(path.to_string_lossy().into_owned())
    }
    pub fn installation_banner(&self, name: &str, draft: &DraftArtwork) -> Option<String> {
        if name.trim().is_empty() {
            return None;
        }
        let game = LibraryGame::from_info(GameInfo {
            name: name.trim().into(),
            path: "installation-draft".into(),
            app_id: None,
            cover_url: None,
            launcher: "PeliGames".into(),
        });
        crate::proton::runtime()
            .ok()?
            .block_on(crate::banners::resolve(draft.root(), &game))
    }
    /// Keeps the draft cover for one entry only. Returns where it was saved.
    pub(crate) fn save_program_cover(
        &self,
        id: &str,
        name: &str,
        draft: &DraftArtwork,
        cover: &str,
    ) -> Result<String, String> {
        let destination = paths::layout::join(self.root(), "covers");
        let cover = draft
            .promote(destination, Some(cover), name)?
            .ok_or("Capa inválida.")?;
        records::set_cover_at::<Settings, GameProfile, ProfileKind>(
            &index(self.root()),
            id,
            &cover,
        )?;
        Ok(cover)
    }
    pub fn finish_installation_artwork(
        &self,
        directory: &Path,
        name: &str,
        draft: &DraftArtwork,
        cover: Option<&str>,
        banner: Option<&str>,
    ) -> Result<Vec<LibraryGame>, String> {
        let index = index(self.root());
        let Some(mut record) = registry::read::<
            records::InstallationRecord<Settings, GameProfile, ProfileKind>,
        >(&index, directory)?
        else {
            return self.library();
        };
        if record.entries.is_empty() {
            return self.library();
        }
        let destination = paths::layout::join(self.root(), "covers");
        let cover = draft.promote(destination.clone(), cover, name)?;
        let banner = draft.promote(destination, banner, &format!("{name}-banner"))?;
        if let Some(cover) = &cover {
            record.cover_url = Some(cover.clone());
            for entry in &mut record.entries {
                entry.cover_url = Some(cover.clone());
            }
            registry::store(&index, &record)?;
        }
        let ids: Vec<_> = record
            .entries
            .iter()
            .map(|entry| entry.path.clone())
            .collect();
        let mut games = self.library()?;
        for game in &mut games {
            if ids.iter().any(|id| id == game.id()) && banner.is_some() {
                game.banner_url = banner.clone();
            }
        }
        crate::library::save(self.root(), &games)?;
        Ok(games)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    #[test]
    fn unregistered_draft_is_disposable_and_does_not_publish_artwork() {
        let root = tempfile::tempdir().unwrap();
        let service = DesktopServices::open(root.path().join("config/PeliGames")).unwrap();
        let draft = DraftArtwork::new().unwrap();
        let temporary = draft.root().to_path_buf();
        let cover = temporary.join("portrait.png");
        image::RgbaImage::from_pixel(2, 3, image::Rgba([10, 20, 30, 255]))
            .save(&cover)
            .unwrap();
        service
            .finish_installation_artwork(
                &root.path().join("not-installed"),
                "Draft",
                &draft,
                Some(cover.to_str().unwrap()),
                None,
            )
            .unwrap();
        let saved = paths::layout::join(service.root(), "covers");
        assert!(!saved.exists() || fs::read_dir(saved).unwrap().next().is_none());
        drop(draft);
        assert!(!temporary.exists());
    }

    #[test]
    fn completed_registration_reuses_promoted_images_after_the_draft_is_removed() {
        let root = tempfile::tempdir().unwrap();
        let service = DesktopServices::open(root.path().join("config/PeliGames")).unwrap();
        let executable = root.path().join("game.exe");
        fs::write(&executable, b"MZfixture").unwrap();
        let runner = root.path().join("GE-fixture");
        fs::create_dir(&runner).unwrap();
        fs::write(runner.join("proton"), "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(runner.join("proton"), fs::Permissions::from_mode(0o755)).unwrap();
        let destination = root.path().join("prefix");
        service
            .add_existing_game(InstallationRequest {
                name: "Fixture".into(),
                directory: destination.to_string_lossy().into_owned(),
                executable: executable.to_string_lossy().into_owned(),
                proton: runner.to_string_lossy().into_owned(),
                cover_url: None,
            })
            .unwrap();
        let draft = DraftArtwork::new().unwrap();
        let temporary = draft.root().to_path_buf();
        let cover = temporary.join("portrait.png");
        let banner = temporary.join("banner.png");
        image::RgbaImage::from_pixel(2, 3, image::Rgba([10, 20, 30, 255]))
            .save(&cover)
            .unwrap();
        image::RgbaImage::from_pixel(6, 2, image::Rgba([30, 20, 10, 255]))
            .save(&banner)
            .unwrap();
        let games = service
            .finish_installation_artwork(
                &destination,
                "Fixture",
                &draft,
                cover.to_str(),
                banner.to_str(),
            )
            .unwrap();
        let game = games.iter().find(|g| g.info.name == "Fixture").unwrap();
        let promoted_cover = game.info.cover_url.clone().unwrap();
        let promoted_banner = game.banner_url.clone().unwrap();
        assert!(!Path::new(&promoted_cover).starts_with(&temporary));
        assert!(!Path::new(&promoted_banner).starts_with(&temporary));
        drop(draft);
        assert!(!temporary.exists());
        assert!(Path::new(&promoted_cover).is_file());
        assert!(Path::new(&promoted_banner).is_file());
        let reread = service.library().unwrap();
        let game = reread.iter().find(|g| g.info.name == "Fixture").unwrap();
        assert_eq!(
            game.info.cover_url.as_deref(),
            Some(promoted_cover.as_str())
        );
        assert_eq!(game.banner_url.as_deref(), Some(promoted_banner.as_str()));
    }
}
