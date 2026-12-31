//! Games whose names complete what a person typed, asked to the public store catalogs.
use super::*;

const LIMIT: usize = 10;
/// A slow store does not hold the answer of the others.
const PATIENCE: Duration = Duration::from_secs(4);
/// The type that the Steam catalog gives to games, and not to add-ons, soundtracks or demos.
const STEAM_GAME: u64 = 0;
/// The other stores do not tell games from what completes them.
const EXTRAS: &[&str] = &["upgrade", "soundtrack", "artbook", "dlc", "season pass", "expansion pass"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameSuggestion {
    pub title: String,
    pub cover: Option<String>,
}

impl GameSuggestion {
    fn new(title: &str, cover: Option<String>) -> Option<Self> {
        let title = title.replace(['™', '®', '©'], "");
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        (!title.is_empty()).then_some(Self { title, cover })
    }
}

/// Fails only when no store answers.
pub async fn search(typed: &str) -> Result<Vec<GameSuggestion>, String> {
    let term = search_query(typed);
    if term.is_empty() {
        return Ok(Vec::new());
    }
    let (steam, epic, gog) = tokio::join!(
        tokio::time::timeout(PATIENCE, steam(&term)),
        tokio::time::timeout(PATIENCE, epic_search(&term)),
        tokio::time::timeout(PATIENCE, gog_search(&term)),
    );
    let (steam, epic, gog) = (steam.ok().flatten(), epic.ok().flatten(), gog.ok().flatten());
    if steam.is_none() && epic.is_none() && gog.is_none() {
        return Err("network".into());
    }
    Ok(merge(
        &term,
        steam.unwrap_or_default(),
        epic.iter().flat_map(epic_games).chain(gog.iter().flat_map(gog_games)),
    ))
}

async fn steam(term: &str) -> Option<Vec<GameSuggestion>> {
    let found = steam_search(term).await?;
    let ids: Vec<u32> = found["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| u32::try_from(item["id"].as_u64()?).ok())
        .collect();
    Some(steam_games(&ids, &steam_items(&ids).await?))
}

/// In the order of the search, which the catalog does not promise to keep.
fn steam_games(ids: &[u32], items: &[Value]) -> Vec<GameSuggestion> {
    ids.iter()
        .filter_map(|id| items.iter().find(|item| item["appid"].as_u64() == Some((*id).into())))
        .filter(|item| item["type"].as_u64() == Some(STEAM_GAME))
        .filter_map(|item| {
            GameSuggestion::new(item["name"].as_str()?, steam_asset_url(item, "library_capsule"))
        })
        .collect()
}

fn epic_games(response: &Value) -> Vec<GameSuggestion> {
    let games = epic_elements(response).into_iter().flatten();
    games
        .filter_map(|game| {
            // The original picture is many times larger than the cover of the library.
            let cover = epic_portrait(game).map(|url| match url.contains('?') {
                true => url,
                false => format!("{url}?w=450&h=600&quality=medium&resize=1"),
            });
            GameSuggestion::new(game["title"].as_str()?, cover)
        })
        .collect()
}

fn gog_games(response: &Value) -> Vec<GameSuggestion> {
    let games = response["products"].as_array().into_iter().flatten();
    games
        .filter_map(|game| {
            GameSuggestion::new(game["title"].as_str()?, image_url(&game["coverVertical"]))
        })
        .collect()
}

/// Steam also understands short names ("gta v"), so all of its games stay. The other stores answer
/// with anything when they have nothing, so theirs need all the typed words.
fn merge(
    typed: &str,
    steam: Vec<GameSuggestion>,
    others: impl Iterator<Item = GameSuggestion>,
) -> Vec<GameSuggestion> {
    let mut games: Vec<GameSuggestion> = Vec::new();
    for game in steam.into_iter().chain(others.filter(|game| has_words(typed, &game.title) && !is_extra(&game.title))) {
        let title = normalized_title(&game.title);
        if games.iter().all(|other| normalized_title(&other.title) != title) {
            games.push(game);
        }
    }
    // Stable: the order of the stores is kept inside each group.
    games.sort_by_key(|game| match () {
        _ if title_score(typed, &game.title) == 100 => 0,
        _ if has_words(typed, &game.title) => 1,
        _ => 2,
    });
    games.truncate(LIMIT);
    games
}

fn is_extra(title: &str) -> bool {
    let title = title.to_lowercase();
    EXTRAS.iter().any(|extra| title.ends_with(extra))
}

/// Each typed word begins one of the title, or the title has all of them together.
fn has_words(typed: &str, title: &str) -> bool {
    let words = |text: &str| {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    let title_words = words(title);
    words(typed).iter().all(|word| title_words.iter().any(|other| other.starts_with(word)))
        || normalized_title(title).contains(&normalized_title(typed))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(title: &str) -> GameSuggestion {
        GameSuggestion::new(title, None).unwrap()
    }
    fn titles(games: &[GameSuggestion]) -> Vec<&str> {
        games.iter().map(|game| game.title.as_str()).collect()
    }

    #[test]
    fn steam_keeps_only_games_in_the_order_of_the_search() {
        let items = [
            json!({"appid": 3, "type": 11, "name": "Example Soundtrack", "success": 1}),
            json!({"appid": 2, "type": 0, "name": "Example™ 2", "success": 1}),
            json!({"appid": 4, "name": ""}),
            json!({"appid": 1, "type": 0, "name": "Example", "success": 1, "assets": {
                "asset_url_format": "steam/apps/1/${FILENAME}?t=5",
                "library_capsule": "library_600x900.jpg"}}),
        ];
        let games = steam_games(&[1, 4, 3, 2], &items);
        assert_eq!(titles(&games), ["Example", "Example 2"]);
        assert_eq!(
            games[0].cover.as_deref(),
            Some("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1/library_600x900.jpg?t=5")
        );
        assert_eq!(games[1].cover, None);
    }

    #[test]
    fn other_stores_add_what_steam_does_not_have() {
        let others = ["Alan Wake", "ALAN WAKE 2", "Alan Wake 2 Deluxe Upgrade", "Gnomoria"].map(game);
        let steam = ["Alan Wake", "Alan Wake's American Nightmare"].map(game).to_vec();
        assert_eq!(
            titles(&merge("alan wake 2", steam, others.into_iter())),
            ["ALAN WAKE 2", "Alan Wake", "Alan Wake's American Nightmare"]
        );
    }

    #[test]
    fn short_and_unfinished_names_are_understood() {
        assert!(has_words("elden rin", "ELDEN RING"));
        assert!(has_words("eldenring", "ELDEN RING"));
        assert!(!has_words("metal slug 4", "METAL SLUG 3"));
        let steam = vec![game("Grand Theft Auto V Enhanced")];
        assert_eq!(merge("gta v", steam, std::iter::empty()).len(), 1);
        let many = (0..19).map(|n| game(&format!("Game {n}"))).collect();
        assert_eq!(merge("game", many, std::iter::empty()).len(), LIMIT);
    }

    #[test]
    fn covers_of_epic_come_in_the_size_of_the_library() {
        let response = json!({"data": {"Catalog": {"searchStore": {"elements": [
            {"title": "Example", "keyImages": [
                {"type": "OfferImageTall", "url": "https://cdn1.epicgames.com/a"}]}]}}}});
        assert_eq!(
            epic_games(&response)[0].cover.as_deref(),
            Some("https://cdn1.epicgames.com/a?w=450&h=600&quality=medium&resize=1")
        );
    }

    /// `cargo test -p peligames-core real_stores -- --ignored --nocapture`
    #[test]
    #[ignore = "asks the stores"]
    fn the_real_stores_complete_names() {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        for (typed, wanted) in [
            ("elden rin", "ELDEN RING"),
            ("alan wake 2", "Alan Wake 2"),
            ("witcher 3", "The Witcher 3: Wild Hunt — Remastered"),
            ("gta v", "Grand Theft Auto V Enhanced"),
            ("metal slug 4", "METAL SLUG 4"),
        ] {
            let start = std::time::Instant::now();
            let games = runtime.block_on(search(typed)).unwrap();
            println!("{typed} {:?} {:?}", start.elapsed(), titles(&games));
            assert!(games.iter().any(|game| game.title == wanted && game.cover.is_some()));
        }
    }
}
