use super::LibraryGame;
pub(crate) fn identity(game: &LibraryGame) -> String {
    format!("{}:{}", game.info.launcher, game.id())
}

/// Resolves the library filter category for a game, matching original `GameGrid.tsx`:
/// Launchers first (via `.peligames-launcher.json`), then `Manual` custom-folder names, then launcher name.
pub(crate) fn category_of(game: &LibraryGame, custom_folders: &[String]) -> String {
    if game
        .category
        .as_deref()
        .is_some_and(|c| c.eq_ignore_ascii_case("launchers"))
    {
        return "Launchers".into();
    }
    if game.info.launcher == "Manual" {
        if let Some(folder) = custom_folders
            .iter()
            .find(|folder| game.info.path.starts_with(folder.as_str()))
        {
            if let Some(name) = std::path::Path::new(folder)
                .file_name()
                .and_then(|n| n.to_str())
                .filter(|n| !n.is_empty())
            {
                return name.to_string();
            }
        }
        return "Manual".into();
    }
    game.info.launcher.clone()
}

/// A selection is a set of categories; an empty set is represented by the existing `all` value.
pub(crate) fn selected(filter: &str, value: &str) -> bool {
    filter.split('\u{1f}').any(|item| item == value)
}
pub(crate) fn toggle_filter(filter: &str, value: &str) -> String {
    if value == "all" {
        return "all".into();
    }
    let mut values = filter
        .split('\u{1f}')
        .filter(|v| *v != "all" && !v.is_empty())
        .map(str::to_owned)
        .collect::<std::collections::BTreeSet<_>>();
    if !values.remove(value) {
        values.insert(value.into());
    }
    if values.is_empty() {
        "all".into()
    } else {
        values.into_iter().collect::<Vec<_>>().join("\u{1f}")
    }
}
pub(crate) fn matches_filter(game: &LibraryGame, filter: &str, folders: &[String]) -> bool {
    filter == "all"
        || (selected(filter, "favorites") && game.favorite)
        || selected(filter, &category_of(game, folders))
}

pub(crate) fn filtered(
    games: &[LibraryGame],
    query: &str,
    filter: &str,
    language: &str,
) -> Vec<usize> {
    let mut result: Vec<_> = games
        .iter()
        .enumerate()
        .filter(|(_, g)| {
            g.info.name.to_lowercase().contains(query) && matches_filter(g, filter, &[])
        })
        .map(|(i, _)| i)
        .collect();
    let collator = collator(language);
    result.sort_by(|a, b| {
        collator
            .compare(&games[*a].info.name, &games[*b].info.name)
            .then_with(|| {
                let key = |g: &LibraryGame| {
                    format!(
                        "{}:{}:{}",
                        if g.info.launcher == "PeliGames" {
                            "own"
                        } else {
                            "all"
                        },
                        g.info.launcher,
                        g.id()
                    )
                };
                key(&games[*a]).cmp(&key(&games[*b]))
            })
    });
    result
}
pub(crate) fn recent_from_filtered(games: &[LibraryGame], all_matching: &[usize]) -> Vec<usize> {
    let mut result: Vec<usize> = all_matching
        .iter()
        .copied()
        .filter(|&i| games[i].last_played > 0)
        .collect();
    result.sort_by_key(|&i| std::cmp::Reverse(games[i].last_played));
    result.truncate(4);
    result
}
#[cfg(test)]
pub(crate) fn recent(games: &[LibraryGame], query: &str, language: &str) -> Vec<usize> {
    let all = filtered(games, query, "all", language);
    recent_from_filtered(games, &all)
}
pub(crate) fn playtime(minutes: u64) -> String {
    if minutes < 1 {
        String::new()
    } else if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} h", (minutes as f64 / 60.).round() as u64)
    }
}
pub(crate) fn days_since(seconds: u64) -> i64 {
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let then = seconds as libc::time_t;
        let mut today: libc::tm = std::mem::zeroed();
        let mut previous: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut today).is_null()
            || libc::localtime_r(&then, &mut previous).is_null()
        {
            return -1;
        }
        for date in [&mut today, &mut previous] {
            date.tm_hour = 0;
            date.tm_min = 0;
            date.tm_sec = 0;
            date.tm_isdst = -1;
        }
        ((libc::mktime(&mut today) - libc::mktime(&mut previous)) as f64 / 86400.).round() as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn game(name: &str, last_played: u64) -> LibraryGame {
        LibraryGame {
            last_played,
            ..LibraryGame::from_info(peligames_desktop::GameInfo {
                name: name.into(),
                path: format!("/fixture/{name}"),
                app_id: None,
                cover_url: None,
                launcher: "PeliGames".into(),
            })
        }
    }
    #[test]
    fn sorting_matches_original_primary_numeric_collation() {
        for language in ["en", "pt-BR"] {
            let games = vec![game("Game 10", 0), game("Game 2", 0), game("Game 1", 0)];
            assert_eq!(filtered(&games, "", "all", language), vec![2, 1, 0]);
            assert_eq!(
                collator(language).compare("Á", "a"),
                std::cmp::Ordering::Equal
            );
        }
    }
    #[test]
    fn recents_require_actual_play_history_and_use_latest_sessions() {
        let games = vec![
            game("A", 1),
            game("B", 0),
            game("C", 8),
            game("D", 3),
            game("E", 4),
            game("F", 5),
        ];
        assert_eq!(recent(&games, "", "en"), vec![2, 5, 4, 3]);
        assert_eq!(filtered(&games, "b", "all", "en"), vec![1]);
        assert!(filtered(&games, "", "favorites", "en").is_empty());
        assert_eq!(playtime(0), "");
        assert_eq!(playtime(59), "59 min");
        assert_eq!(playtime(90), "2 h");
    }
}

/// Compares names as the original interface: numbers by value, case and accents ignored.
pub(crate) fn collator(language: &str) -> &'static icu_collator::CollatorBorrowed<'static> {
    use icu_collator::{
        Collator, CollatorPreferences,
        options::{CollatorOptions, Strength},
        preferences::CollationNumericOrdering,
    };
    static EN: std::sync::OnceLock<icu_collator::CollatorBorrowed<'static>> =
        std::sync::OnceLock::new();
    static PT: std::sync::OnceLock<icu_collator::CollatorBorrowed<'static>> =
        std::sync::OnceLock::new();
    let target = if language == "pt-BR" { &PT } else { &EN };
    target.get_or_init(|| {
        let locale: icu_locale::Locale = language.parse().expect("supported application locale");
        let mut prefs: CollatorPreferences = locale.into();
        prefs.numeric_ordering = Some(CollationNumericOrdering::True);
        let mut options = CollatorOptions::default();
        options.strength = Some(Strength::Primary);
        Collator::try_new(prefs, options).expect("embedded collation data")
    })
}

#[derive(Clone)]
pub(super) struct RememberedArtwork {
    pub name: String,
    pub source: Option<String>,
    pub cover: Option<String>,
    pub banner: Option<String>,
}
impl RememberedArtwork {
    pub fn apply(&self, game: &mut LibraryGame) -> bool {
        if self.name != game.info.name || self.source != game.info.cover_url {
            return false;
        }
        let mut found = false;
        if let Some(path) = self
            .cover
            .as_deref()
            .and_then(peligames_desktop::library::local_artwork_path)
        {
            let saved = path.to_string_lossy().into_owned();
            if game.automatic_cover_url == self.source || game.automatic_cover_url.is_none() {
                game.automatic_cover_url = Some(saved.clone());
            }
            game.info.cover_url = Some(saved);
            found = true;
        }
        if let Some(path) = self
            .banner
            .as_deref()
            .and_then(peligames_desktop::library::local_artwork_path)
        {
            game.banner_url = Some(path.to_string_lossy().into_owned());
            found = true;
        }
        found
    }
}
pub(crate) fn artwork_key(game: &LibraryGame) -> String {
    format!(
        "{}:{}:{:?}",
        identity(game),
        game.info.name,
        game.info.cover_url
    )
}

#[cfg(test)]
mod remembered_artwork_tests {
    use super::{LibraryGame, RememberedArtwork};
    #[test]
    fn rescanned_urls_reuse_local_art_without_overwriting_renamed_or_changed_games() {
        let root =
            std::env::temp_dir().join(format!("peligames-cover-reuse-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("cover with space.jpg");
        std::fs::write(&path, b"fixture").unwrap();
        let mut game = LibraryGame::from_info(peligames_desktop::GameInfo {
            name: "Game".into(),
            path: "/fixture/game".into(),
            app_id: None,
            cover_url: Some("https://cdn2.steamgriddb.com/old.jpg".into()),
            launcher: "Steam".into(),
        });
        let original = game.clone();
        let saved = RememberedArtwork {
            name: game.info.name.clone(),
            source: game.info.cover_url.clone(),
            cover: Some(path.to_string_lossy().into_owned()),
            banner: None,
        };
        assert!(saved.apply(&mut game));
        assert_eq!(game.info.cover_url.as_deref(), path.to_str());
        let mut renamed = original.clone();
        renamed.info.name = "Other game".into();
        assert!(!saved.apply(&mut renamed));
        let mut changed = original.clone();
        changed.info.cover_url = Some("/fixture/custom.jpg".into());
        assert!(!saved.apply(&mut changed));
        std::fs::remove_file(&path).unwrap();
        assert!(!saved.apply(&mut original.clone()));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn category_of_groups_launchers_and_manual_custom_folder_names() {
        let mut launcher = LibraryGame {
            category: Some("Launchers".into()),
            ..LibraryGame::from_info(peligames_desktop::GameInfo {
                name: "EA app".into(),
                path: "peligames:/Games/EA/EA.exe".into(),
                app_id: None,
                cover_url: None,
                launcher: "PeliGames".into(),
            })
        };
        assert_eq!(super::category_of(&launcher, &[]), "Launchers");

        launcher.category = None;
        launcher.info.launcher = "Manual".into();
        launcher.info.path = "/mnt/ssd/IndieGames/Celeste".into();
        assert_eq!(
            super::category_of(&launcher, &["/mnt/ssd/IndieGames".into()]),
            "IndieGames"
        );
        assert_eq!(super::category_of(&launcher, &[]), "Manual");
    }
}

#[cfg(test)]
mod polish_filter_tests {
    #[test]
    fn polish_multiple_filters_toggle_without_losing_other_categories() {
        let first = super::toggle_filter("all", "Steam");
        let both = super::toggle_filter(&first, "Heroic");
        assert!(super::selected(&both, "Steam"));
        assert!(super::selected(&both, "Heroic"));
        let heroic = super::toggle_filter(&both, "Steam");
        assert_eq!(heroic, "Heroic");
        assert_eq!(super::toggle_filter(&heroic, "Heroic"), "all");
        assert_eq!(super::toggle_filter(&both, "all"), "all");
    }
}
