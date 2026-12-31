//! What Battle.net calls its games: the product codes of its records, the names people know and
//! the codes its launcher takes to start them.

struct Product {
    id: &'static str,
    title: &'static str,
    /// Of `Battle.net.exe --exec="launch <code>"`, for the products known to have one.
    launch: Option<&'static str>,
}

const fn game(id: &'static str, title: &'static str, launch: &'static str) -> Product {
    Product { id, title, launch: Some(launch) }
}

const fn listed(id: &'static str, title: &'static str) -> Product {
    Product { id, title, launch: None }
}

const PRODUCTS: &[Product] = &[
    game("fenris", "Diablo IV", "Fen"),
    game("osi", "Diablo II: Resurrected", "OSI"),
    game("d3", "Diablo III", "D3"),
    game("anbs", "Diablo Immortal", "ANBS"),
    listed("d2", "Diablo II"),
    listed("d2lod", "Diablo II: Lord of Destruction"),
    listed("drtl", "Diablo"),
    listed("drtl2", "Diablo: Hellfire"),
    game("wow", "World of Warcraft", "WoW"),
    listed("wow_classic", "World of Warcraft Classic"),
    listed("wow_classic_era", "World of Warcraft Classic Era"),
    listed("wow_anniversary", "World of Warcraft Classic Anniversary"),
    listed("wowf", "WoW: Forever"),
    game("pro", "Overwatch", "Pro"),
    game("hsb", "Hearthstone", "WTCG"),
    game("hero", "Heroes of the Storm", "Hero"),
    game("s1", "StarCraft: Remastered", "S1"),
    game("s2", "StarCraft II", "S2"),
    game("w3", "Warcraft III: Reforged", "W3"),
    listed("w1r", "Warcraft: Remastered"),
    listed("w2r", "Warcraft II: Remastered"),
    listed("war1", "Warcraft: Orcs & Humans"),
    listed("w2bn", "Warcraft II: Battle.net Edition"),
    listed("gryphon", "Warcraft Rumble"),
    game("rtro", "Blizzard Arcade Collection", "RTRO"),
    game("viper", "Call of Duty: Black Ops 4", "VIPR"),
    game("odin", "Call of Duty: Modern Warfare", "ODIN"),
    game("lazr", "Call of Duty: Modern Warfare 2 Campaign Remastered", "LAZR"),
    game("zeus", "Call of Duty: Black Ops Cold War", "ZEUS"),
    game("fore", "Call of Duty: Vanguard", "FORE"),
    game("auks", "Call of Duty", "AUKS"),
    game("wlby", "Crash Bandicoot 4: It's About Time", "WLBY"),
];

fn product(id: &str) -> Option<&'static Product> {
    PRODUCTS.iter().find(|product| product.id == id)
}

pub fn title(id: &str) -> Option<&'static str> {
    product(id).map(|product| product.title)
}

pub fn launch_code(id: &str) -> Option<&'static str> {
    product(id)?.launch
}

/// Whether `id` can be a product code, which goes in commands.
pub fn is_product(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}
