//! Public store catalog searches. No launcher installation or account credentials required.
pub mod suggestions;

use reqwest::Client;
use serde_json::{Value, json};
use std::{sync::OnceLock, time::Duration};

pub fn client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .user_agent(format!("PeliGames/{}", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(12))
            .build()
            .expect("valid store client configuration")
    })
}

fn normalized_title(title: &str) -> String {
    title
        .chars()
        .filter(|c| c.is_alphanumeric() && *c != '™' && *c != '®')
        .flat_map(char::to_lowercase)
        .collect()
}

/// Heroic/custom libraries may include the original release year. The PC
/// catalogs list the 2018 God of War simply as "God of War". Keep other games
/// and years intact so this alias cannot match Ragnarök or the 2005 original.
pub fn catalog_title(title: &str) -> &str {
    if normalized_title(title) == "godofwar2018" {
        "God of War"
    } else {
        title
    }
}

const EDITION_SUFFIXES: &[&str] = &[
    "game of the year edition",
    "anniversary edition",
    "definitive edition",
    "ultimate edition",
    "complete edition",
    "enhanced edition",
    "infernal edition",
    "standard edition",
    "deluxe edition",
    "goty edition",
    "gold edition",
];

/// Strips a trailing edition suffix when at least a 4-character title remains.
pub fn base_edition_title(title: &str) -> Option<&str> {
    let trimmed = title.trim();
    for suffix in EDITION_SUFFIXES {
        let Some(split_at) = trimmed.len().checked_sub(suffix.len()) else {
            continue;
        };
        if !trimmed.is_char_boundary(split_at) {
            continue;
        }
        let (head, tail) = trimmed.split_at(split_at);
        if tail.eq_ignore_ascii_case(suffix)
            && head.chars().last().is_some_and(|c| !c.is_alphanumeric())
        {
            let base = head.trim_end_matches([' ', '-', '–', '—', ':']);
            if base.chars().filter(|c| c.is_alphanumeric()).count() >= 4 {
                return Some(base);
            }
        }
    }
    None
}

/// Cleans catalog query text for external store search endpoints without altering title matching.
pub fn search_query(title: &str) -> String {
    catalog_title(title)
        // The store of Steam finds nothing for a name with a loose dash, even its own.
        .replace(['_', '–', '—'], " ")
        .replace(['™', '®'], "")
        .split_whitespace()
        .filter(|word| *word != "-")
        .collect::<Vec<_>>()
        .join(" ")
}

fn search_queries(title: &str) -> Vec<String> {
    let primary = search_query(title);
    let mut queries = Vec::new();
    if !primary.is_empty() {
        queries.push(primary.clone());
    }
    if let Some(base) = base_edition_title(title) {
        let secondary = search_query(base);
        if !secondary.is_empty() && secondary != primary {
            queries.push(secondary);
        }
    }
    queries
}

fn without_brand(title: &str) -> &str {
    for prefix in ["disneypixar", "easports", "disney"] {
        if let Some(rest) = title.strip_prefix(prefix).filter(|rest| !rest.is_empty()) {
            return rest;
        }
    }
    title
}

pub fn title_score(query: &str, title: &str) -> u8 {
    let query = normalized_title(catalog_title(query));
    let title = normalized_title(catalog_title(title));
    if query.is_empty() {
        return 0;
    }
    if query == title {
        return 100;
    }
    let query = without_brand(&query);
    let title = without_brand(&title);
    if query == title {
        return 95;
    }
    // Only allow known edition suffixes; a sequel, DLC or demo is a different game.
    let is_edition = |rest: Option<&str>| {
        rest.is_some_and(|rest| EDITION_SUFFIXES.iter().any(|name| name.replace(' ', "") == rest))
    };
    if query.len() >= 4
        && (is_edition(title.strip_prefix(query)) || is_edition(query.strip_prefix(title)))
    {
        return 90;
    }
    0
}

fn steam_asset_url(item: &Value, kind: &str) -> Option<String> {
    if item["success"].as_u64() != Some(1) {
        return None;
    }
    let app_id = item["appid"].as_u64()?;
    let assets = &item["assets"];
    let template = assets["asset_url_format"].as_str()?;
    let file = assets[kind].as_str()?;
    if !template.starts_with(&format!("steam/apps/{app_id}/"))
        || !template.contains("${FILENAME}")
        || file.is_empty()
        || file.contains("..")
    {
        return None;
    }
    Some(format!(
        "https://shared.akamai.steamstatic.com/store_item_assets/{}",
        template.replace("${FILENAME}", file)
    ))
}

pub async fn fetch_steam_assets(app_ids: &[u32]) -> std::collections::HashMap<u32, String> {
    fetch_steam_asset_kind(app_ids, "library_capsule").await
}

async fn fetch_steam_asset_kind(
    app_ids: &[u32],
    kind: &str,
) -> std::collections::HashMap<u32, String> {
    steam_items(app_ids)
        .await
        .unwrap_or_default()
        .iter()
        .filter_map(|item| {
            let id = u32::try_from(item["appid"].as_u64()?).ok()?;
            Some((id, steam_asset_url(item, kind)?))
        })
        .collect()
}

/// What the Steam catalog tells about each program. `None` when it does not answer.
pub(crate) async fn steam_items(app_ids: &[u32]) -> Option<Vec<Value>> {
    if app_ids.is_empty() {
        return Some(Vec::new());
    }
    let input = json!({"ids":app_ids.iter().map(|id| json!({"appid":id})).collect::<Vec<_>>(),
        "context":{"language":"english","country_code":"US"},"data_request":{"include_assets":true,"include_platforms":true}});
    let url = format!(
        "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={}",
        urlencoding::encode(&input.to_string())
    );
    let mut data = get_json(&url, None).await?;
    match data.pointer_mut("/response/store_items").map(Value::take) {
        Some(Value::Array(items)) => Some(items),
        _ => Some(Vec::new()),
    }
}

async fn get_json(url: &str, bearer: Option<&str>) -> Option<Value> {
    let mut request = client().get(url);
    if let Some(token) = bearer {
        request = request.header("Authorization", format!("Bearer {token}"));
    }
    request
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json::<Value>()
        .await
        .ok()
}

async fn steam_search(query: &str) -> Option<Value> {
    let url = format!(
        "https://store.steampowered.com/api/storesearch/?term={}&l=english&cc=US",
        urlencoding::encode(query)
    );
    get_json(&url, None).await
}

async fn steam_search_ids(name: &str) -> Option<Vec<u32>> {
    let mut had_response = false;
    for query in search_queries(name) {
        let Some(response) = steam_search(&query).await else {
            continue;
        };
        had_response = true;
        let ids = steam_match_ids(name, &response);
        if !ids.is_empty() {
            return Some(ids);
        }
    }
    had_response.then(Vec::new)
}

/// The number in Steam of the game with this name. `None` when the store does not answer.
pub(crate) async fn steam_id_of(name: &str) -> Option<Option<u32>> {
    Some(steam_search_ids(name).await?.into_iter().next())
}

fn steam_match_ids(name: &str, response: &Value) -> Vec<u32> {
    let Some(items) = response["items"].as_array() else {
        return Vec::new();
    };
    let mut candidates: Vec<_> = items
        .iter()
        .filter_map(|game| {
            let score = title_score(name, game["name"].as_str()?);
            if score == 0 {
                return None;
            }
            Some((score, u32::try_from(game["id"].as_u64()?).ok()?))
        })
        .collect();
    candidates.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    candidates.into_iter().take(3).map(|(_, id)| id).collect()
}

pub async fn fetch_steam_covers(name: &str) -> Vec<String> {
    let Some(ids) = steam_search_ids(name).await else {
        return Vec::new();
    };
    if ids.is_empty() {
        return Vec::new();
    }
    let assets = fetch_steam_assets(&ids).await;
    ids.into_iter()
        .filter_map(|id| assets.get(&id).cloned())
        .collect()
}

pub async fn fetch_steam_cover(name: &str) -> Option<String> {
    fetch_steam_covers(name).await.into_iter().next()
}

fn image_url(value: &Value) -> Option<String> {
    let url = value.as_str()?;
    url.starts_with("https://").then(|| url.to_string())
}

fn epic_portrait(game: &Value) -> Option<String> {
    let images = game["keyImages"].as_array()?;
    ["DieselGameBoxTall", "OfferImageTall", "DieselStoreFrontTall"].iter().find_map(|kind| {
        images
            .iter()
            .filter(|image| image["type"].as_str() == Some(kind))
            .find_map(|image| image_url(&image["url"]))
    })
}

fn epic_elements(response: &Value) -> Option<&Vec<Value>> {
    response.pointer("/data/Catalog/searchStore/elements")?.as_array()
}

pub fn epic_covers(name: &str, response: &Value) -> Vec<String> {
    let Some(elements) = epic_elements(response) else {
        return Vec::new();
    };
    let mut candidates: Vec<_> = elements
        .iter()
        .filter_map(|game| {
            let score = title_score(name, game["title"].as_str()?);
            if score == 0 {
                return None;
            }
            Some((score, epic_portrait(game)?))
        })
        .collect();
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    let mut urls = Vec::new();
    for (_, url) in candidates {
        if !urls.contains(&url) {
            urls.push(url);
        }
    }
    urls
}

pub fn epic_cover(name: &str, response: &Value) -> Option<String> {
    epic_covers(name, response).into_iter().next()
}

pub fn gog_covers(name: &str, response: &Value) -> Vec<String> {
    let Some(products) = response["products"].as_array() else {
        return Vec::new();
    };
    let mut candidates: Vec<_> = products
        .iter()
        .filter_map(|game| {
            let score = title_score(name, game["title"].as_str()?);
            (score > 0)
                .then_some(score)
                .zip(image_url(&game["coverVertical"]))
        })
        .collect();
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    let mut urls = Vec::new();
    for (_, url) in candidates {
        if !urls.contains(&url) {
            urls.push(url);
        }
    }
    urls
}

pub fn gog_cover(name: &str, response: &Value) -> Option<String> {
    gog_covers(name, response).into_iter().next()
}

async fn epic_search(term: &str) -> Option<Value> {
    let query = format!(
        "query {{ Catalog {{ searchStore(keywords:{}, country:\"US\", locale:\"en-US\", count:10) {{ elements {{ title keyImages {{ type url }} }} }} }} }}",
        json!(term)
    );
    let url =
        format!("https://store.epicgames.com/graphql?query={}", urlencoding::encode(&query));
    get_json(&url, None).await
}

pub async fn fetch_epic_covers(name: &str) -> Vec<String> {
    for term in search_queries(name) {
        let Some(response) = epic_search(&term).await else {
            continue;
        };
        let urls = epic_covers(name, &response);
        if !urls.is_empty() {
            return urls;
        }
    }
    Vec::new()
}

pub async fn fetch_epic_cover(name: &str) -> Option<String> {
    fetch_epic_covers(name).await.into_iter().next()
}

async fn gog_search(term: &str) -> Option<Value> {
    let query = format!("like:{term}");
    let url = format!(
        "https://catalog.gog.com/v1/catalog?query={}&limit=10&productType=in%3Agame%2Cpack&countryCode=US&locale=en-US&currencyCode=USD",
        urlencoding::encode(&query)
    );
    get_json(&url, None).await
}

pub async fn fetch_gog_covers(name: &str) -> Vec<String> {
    for term in search_queries(name) {
        let Some(response) = gog_search(&term).await else {
            continue;
        };
        let urls = gog_covers(name, &response);
        if !urls.is_empty() {
            return urls;
        }
    }
    Vec::new()
}

pub async fn fetch_gog_cover(name: &str) -> Option<String> {
    fetch_gog_covers(name).await.into_iter().next()
}

pub async fn fetch_cover_candidates(name: &str) -> Vec<String> {
    let (epic, gog) = tokio::join!(fetch_epic_covers(name), fetch_gog_covers(name));
    let mut urls = Vec::new();
    for url in epic.into_iter().chain(gog) {
        if !urls.contains(&url) {
            urls.push(url);
        }
    }
    urls
}

pub async fn fetch_cover(name: &str) -> Option<String> {
    fetch_cover_candidates(name).await.into_iter().next()
}

#[derive(serde::Deserialize)]
struct SteamGridSearchResponse {
    data: Vec<SteamGridGame>,
}

#[derive(serde::Deserialize)]
struct SteamGridGame {
    id: u32,
}

#[derive(serde::Deserialize)]
struct SteamGridGridResponse {
    data: Vec<SteamGridGrid>,
}

#[derive(serde::Deserialize)]
struct SteamGridGrid {
    url: String,
}

pub fn parse_steamgriddb_game_id(response: &Value) -> Option<u32> {
    serde_json::from_value::<SteamGridSearchResponse>(response.clone())
        .ok()?
        .data
        .first()
        .map(|game| game.id)
}

pub fn parse_steamgriddb_grid_urls(response: &Value) -> Vec<String> {
    let Ok(parsed) = serde_json::from_value::<SteamGridGridResponse>(response.clone()) else {
        return Vec::new();
    };
    parsed
        .data
        .into_iter()
        .map(|grid| grid.url)
        .filter(|url| url.starts_with("https://"))
        .collect()
}

pub fn parse_steamgriddb_grid_url(response: &Value) -> Option<String> {
    parse_steamgriddb_grid_urls(response).into_iter().next()
}

/// Fetches portrait covers from SteamGridDB when the user configured a personal API key.
pub async fn fetch_steamgriddb_covers(name: &str, api_key: &str) -> Vec<String> {
    let key = api_key.trim();
    if key.is_empty() || name.trim().is_empty() {
        return Vec::new();
    }
    for term in search_queries(name) {
        let search_url = format!(
            "https://www.steamgriddb.com/api/v2/search/autocomplete/{}",
            urlencoding::encode(&term)
        );
        let Some(search_json) = get_json(&search_url, Some(key)).await else {
            continue;
        };
        let Some(game_id) = parse_steamgriddb_game_id(&search_json) else {
            continue;
        };
        let grid_url = format!(
            "https://www.steamgriddb.com/api/v2/grids/game/{game_id}?dimensions=600x900,342x482"
        );
        let Some(grid_json) = get_json(&grid_url, Some(key)).await else {
            continue;
        };
        let urls = parse_steamgriddb_grid_urls(&grid_json);
        if !urls.is_empty() {
            return urls;
        }
    }
    Vec::new()
}

pub async fn fetch_steamgriddb_cover(name: &str, api_key: &str) -> Option<String> {
    fetch_steamgriddb_covers(name, api_key).await.into_iter().next()
}

/// Horizontal artwork is independent of the launcher that installed the game.
/// Return candidates: the UI verifies that an image loads before replacing its cover fallback.
pub async fn fetch_steam_banners(name: &str, app_id: Option<&str>) -> Option<Vec<String>> {
    let ids = match app_id
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|id| *id > 0)
    {
        Some(id) => vec![id],
        None => steam_search_ids(name).await?,
    };
    let assets = fetch_steam_asset_kind(&ids, "library_hero").await;
    let mut urls = Vec::new();
    for id in ids {
        if let Some(url) = assets.get(&id) {
            urls.push(url.clone());
        }
        let legacy =
            format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/library_hero.jpg");
        if !urls.contains(&legacy) {
            urls.push(legacy);
        }
    }
    Some(urls)
}

#[cfg(test)]
mod banner_tests {
    use super::*;
    #[test]
    fn name_search_does_not_confuse_sequels_and_dlc() {
        let response = json!({"items":[
            {"id":2,"name":"Game Two"}, {"id":3,"name":"Game DLC"},
            {"id":4,"name":"Game Deluxe Edition"}, {"id":1,"name":"Game"}
        ]});
        assert_eq!(steam_match_ids("Game", &response), vec![1, 4]);
        assert!(steam_match_ids("Other game", &response).is_empty());
        let response = json!({"items":[
            {"id":2536520,"name":"Diablo II: Resurrected – Infernal Edition"},
            {"id":4523200,"name":"Diablo II: Resurrected - Original Soundtrack"}
        ]});
        assert_eq!(steam_match_ids("Diablo II: Resurrected", &response), vec![2536520]);
    }
    #[test]
    fn banner_uses_horizontal_asset_not_the_portrait() {
        let item = json!({"success":1,"appid":42,"assets":{
            "asset_url_format":"steam/apps/42/hash/${FILENAME}",
            "library_hero":"hero.jpg","library_capsule":"portrait.jpg"}});
        assert!(
            steam_asset_url(&item, "library_hero")
                .unwrap()
                .ends_with("/hero.jpg")
        );
        assert!(
            steam_asset_url(&item, "library_capsule")
                .unwrap()
                .ends_with("/portrait.jpg")
        );
        assert!(steam_asset_url(&item, "missing").is_none());
    }
    #[test]
    fn missing_search_and_invalid_asset_do_not_create_a_banner() {
        assert!(steam_match_ids("Game", &json!({})).is_empty());
        assert!(steam_asset_url(&json!({"success":0}), "library_hero").is_none());
        let item = json!({"success":1,"appid":42,"assets":{
            "asset_url_format":"steam/apps/42/${FILENAME}","library_hero":"../hero.jpg"}});
        assert!(steam_asset_url(&item, "library_hero").is_none());
    }
    #[test]
    fn epic_gog_and_steamgriddb_parsers_require_https_and_exact_title_matches() {
        let epic = json!({"data":{"Catalog":{"searchStore":{"elements":[
            {"title":"Example Sequel","keyImages":[{"type":"DieselGameBoxTall","url":"https://cdn.example/bad.jpg"}]},
            {"title":"Example","keyImages":[
                {"type":"OfferImageWide","url":"https://cdn.example/wide.jpg"},
                {"type":"DieselGameBoxTall","url":"https://cdn.example/tall.jpg"}
            ]}
        ]}}}});
        assert_eq!(epic_cover("Example", &epic).as_deref(), Some("https://cdn.example/tall.jpg"));

        let gog = json!({"products":[
            {"title":"Example","coverVertical":"http://insecure.example/a.jpg"},
            {"title":"Example Deluxe Edition","coverVertical":"https://cdn.example/gog.jpg"}
        ]});
        assert_eq!(gog_cover("Example", &gog).as_deref(), Some("https://cdn.example/gog.jpg"));

        assert_eq!(
            parse_steamgriddb_game_id(&json!({"success": true, "data": [{"id": 777}]})),
            Some(777)
        );
        assert_eq!(
            parse_steamgriddb_grid_url(&json!({"success": true, "data": [
                {"url": "http://bad.example/a.png"},
                {"url": "https://cdn2.steamgriddb.com/good.png"}
            ]})).as_deref(),
            Some("https://cdn2.steamgriddb.com/good.png")
        );
    }

    #[test]
    fn edition_fallback_queries_and_candidate_lists_cover_fallout_style_editions() {
        assert_eq!(
            base_edition_title("Fallout: New Vegas Ultimate Edition"),
            Some("Fallout: New Vegas")
        );
        assert_eq!(
            base_edition_title("Fallout: New Vegas - Ultimate Edition"),
            Some("Fallout: New Vegas")
        );
        assert_eq!(base_edition_title("Game of the Year Edition"), None);
        assert_eq!(
            search_queries("STAR WARS™: The Force Unleashed™ Ultimate Sith Edition"),
            vec!["STAR WARS: The Force Unleashed Ultimate Sith Edition"]
        );
        assert_eq!(
            search_queries("Fallout: New Vegas Ultimate Edition"),
            vec![
                "Fallout: New Vegas Ultimate Edition",
                "Fallout: New Vegas",
            ]
        );
        let steam = json!({"items": [
            {"id": 22380, "name": "Fallout: New Vegas"},
            {"id": 72760, "name": "Fallout New Vegas: Lonesome Road"}
        ]});
        assert_eq!(
            steam_match_ids("Fallout: New Vegas Ultimate Edition", &steam),
            vec![22380]
        );
        let sgd_urls = parse_steamgriddb_grid_urls(&json!({"success": true, "data": [
            {"url": "https://cdn2.steamgriddb.com/1.png"},
            {"url": "https://cdn2.steamgriddb.com/2.png"}
        ]}));
        assert_eq!(
            sgd_urls,
            vec![
                "https://cdn2.steamgriddb.com/1.png",
                "https://cdn2.steamgriddb.com/2.png",
            ]
        );
    }
}

#[cfg(test)]
mod search_tests {
    use super::{search_query, title_score};

    #[test]
    fn loose_dashes_leave_the_search_and_the_name_is_still_the_same() {
        for (title, query) in [
            ("The Witcher 3: Wild Hunt — Remastered", "The Witcher 3: Wild Hunt Remastered"),
            ("The Smurfs – Dreams", "The Smurfs Dreams"),
            ("The Last of Us - Part I", "The Last of Us Part I"),
            ("Marvel’s Spider-Man", "Marvel’s Spider-Man"),
        ] {
            assert_eq!(search_query(title), query);
            assert_eq!(title_score(title, query), 100);
        }
    }
}
