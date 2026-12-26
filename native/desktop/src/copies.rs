//! Desktop facade for duplicating PeliGames-managed installations within an explicit root.
use super::DesktopServices;
pub use peligames_core::game_copies::{CopyKind, CopyOptions, CopyRequest};
use peligames_core::{game_copies, paths};

pub fn new_copy_id() -> String {
    game_copies::new_operation_id()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreatedCopy {
    pub path: String,
    pub name: String,
}

impl DesktopServices {
    pub fn game_copy_options(
        &self,
        path: &str,
        parent: Option<&str>,
    ) -> Result<CopyOptions, String> {
        let index = paths::layout::join(&self.root, "installed-destinations.json");
        game_copies::options_at(&index, path, parent)
    }

    pub fn duplicate_peligames_game(
        &self,
        request: CopyRequest,
        id: String,
        progress: impl Fn(&str),
    ) -> Result<CreatedCopy, String> {
        let index = paths::layout::join(&self.root, "installed-destinations.json");
        let entry = game_copies::create_at(&index, request, id, false, progress)?;
        Ok(CreatedCopy {
            path: entry.path,
            name: entry.name,
        })
    }

    pub fn cancel_game_copy(&self, id: &str) -> Result<(), String> {
        game_copies::cancel(id)
    }

    pub fn game_copy_busy(&self) -> bool {
        game_copies::busy()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{installation::InstallationRequest, library};
    use std::fs;

    #[test]
    fn desktop_copy_options_and_create_register_copy_in_library() {
        let root = std::env::temp_dir().join(format!(
            "peligames-desktop-copy-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let app = root.join("app");
        let home = root.join("home");
        let games = root.join("games");
        let orig = games.join("Orig");
        let runner = root.join("wine");
        fs::create_dir_all(&games).unwrap();
        fs::create_dir_all(runner.join("bin")).unwrap();
        let exe = games.join("game.exe");
        fs::write(&exe, b"MZ\x90\0").unwrap();
        fs::write(runner.join("bin/wine"), b"#!/bin/sh\nexit 0\n").unwrap();
        fs::write(runner.join("bin/wineserver"), b"#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(runner.join("bin/wine"), fs::Permissions::from_mode(0o755))
                .unwrap();
            fs::set_permissions(
                runner.join("bin/wineserver"),
                fs::Permissions::from_mode(0o755),
            )
            .unwrap();
        }

        let services = DesktopServices::open(app).unwrap();
        let added_list = services
            .add_existing_game(InstallationRequest {
                directory: orig.to_string_lossy().into_owned(),
                executable: exe.to_string_lossy().into_owned(),
                proton: runner.to_string_lossy().into_owned(),
                name: "Meu Jogo".into(),
                cover_url: None,
            })
            .unwrap();
        fs::create_dir_all(orig.join("drive_c")).unwrap();
        let added_path = added_list[0].id().to_string();

        let opts = services.game_copy_options(&added_path, None).unwrap();
        assert_eq!(opts.suggested_name, "Meu Jogo (1)");

        let op_id = "00000000-0000-4000-8000-000000000001".to_string();
        let copied = services
            .duplicate_peligames_game(
                CopyRequest {
                    path: added_path,
                    name: opts.suggested_name.clone(),
                    parent: opts.parent.clone(),
                    kind: CopyKind::Full,
                    acknowledged: true,
                },
                op_id,
                |_| {},
            )
            .unwrap();
        assert_eq!(copied.name, "Meu Jogo (1)");

        let list = library::scan(&home, &services.root).unwrap();
        assert_eq!(list.len(), 2);
        assert!(list.iter().any(|g| g.id() == copied.path));

        let _ = fs::remove_dir_all(root);
    }
}
