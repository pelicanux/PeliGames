//! A Lutris game that can change its runner, for the tests of this crate and of the services.
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Registers the game `42` under `home` and returns where its configuration goes.
pub fn register(home: &Path) -> PathBuf {
    let data = home.join(".local/share/lutris");
    fs::create_dir_all(&data).unwrap();
    rusqlite::Connection::open(data.join("pga.db"))
        .unwrap()
        .execute_batch(
            "CREATE TABLE games (id INTEGER, name TEXT, configpath TEXT, installed INTEGER);
             INSERT INTO games VALUES (42, 'Fixture Game', 'fixture', 1);",
        )
        .unwrap();
    home.join(".config/lutris/games/fixture.yml")
}

pub fn configure(config: &Path) {
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(config, "game:\n  exe: /fixture.exe\nwine:\n  version: old\n").unwrap();
}
