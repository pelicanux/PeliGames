//! The pictures of the games that have none: a cartridge with a band of some color, always the
//! same one for the same game, and a shelf where it is in the light. The name goes over its label.
//! The launchers of other stores have cartridges of their own, with the mark of each one.
use image::{ImageFormat, ImageResult, RgbaImage};

/// It takes the place of the address of a picture, so that it is drawn as any other.
const SOURCE: &str = "peligames-generic:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GenericArt {
    pub source: &'static str,
    cover: &'static [u8],
    banner: &'static [u8],
}

macro_rules! arts {
    ($($name:literal),*) => {
        &[$(GenericArt {
            source: concat!("peligames-generic:", $name),
            cover: include_bytes!(concat!("generic/", $name, "-cover.png")),
            banner: include_bytes!(concat!("generic/", $name, "-banner.png")),
        }),*]
    };
}

/// Where the label begins, as a part of the width of the cover.
pub const LABEL_INSET: f32 = 0.15;

const ARTS: &[GenericArt] = arts!["blue", "red", "green"];
/// In the order of `STORE_NAMES`.
const STORES: &[GenericArt] = arts!["ea", "ubisoft", "battle-net"];
const STORE_NAMES: [&str; 3] = ["ea app", "ubisoft connect", "battle.net"];

impl GenericArt {
    /// The launcher of a store called `name`.
    pub fn of_store(name: &str) -> Option<&'static Self> {
        let name = name.trim().to_lowercase();
        let index = STORE_NAMES.iter().position(|store| *store == name)?;
        STORES.get(index)
    }

    pub fn of(name: &str) -> &'static Self {
        if let Some(store) = Self::of_store(name) {
            return store;
        }
        // FNV-1a: it has to give the same result in every version of the launcher.
        let mix = |hash: u32, byte: u8| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        let hash = name.trim().to_lowercase().bytes().fold(0x811c_9dc5, mix);
        &ARTS[(hash >> 8) as usize % ARTS.len()]
    }

    pub fn from_source(source: &str) -> Option<&'static Self> {
        source.starts_with(SOURCE).then(|| ARTS.iter().chain(STORES).find(|art| art.source == source))?
    }

    pub fn picture(&self, banner: bool) -> ImageResult<RgbaImage> {
        let bytes = if banner { self.banner } else { self.cover };
        Ok(image::load_from_memory_with_format(bytes, ImageFormat::Png)?.into_rgba8())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_keeps_its_picture_and_the_others_vary() {
        assert_eq!(GenericArt::of("BattleCat"), GenericArt::of(" battlecat "));
        let names = ["BattleCat", "Among Us", "Hades", "Celeste", "Doom", "Braid", "Portal", "Rez"];
        let seen: std::collections::BTreeSet<_> =
            names.iter().map(|name| GenericArt::of(name).source).collect();
        assert!(seen.len() >= 3, "{seen:?}");
    }

    #[test]
    fn each_store_has_its_own_picture() {
        assert_eq!(STORES.len(), STORE_NAMES.len());
        assert_eq!(GenericArt::of("EA app").source, "peligames-generic:ea");
        assert_eq!(GenericArt::of("Battle.net").source, "peligames-generic:battle-net");
        assert_eq!(GenericArt::of_store("EA app 2"), None);
    }

    #[test]
    fn every_picture_is_read_in_its_size() {
        for art in ARTS.iter().chain(STORES) {
            assert_eq!(GenericArt::from_source(art.source), Some(art));
            assert_eq!(art.picture(false).unwrap().dimensions(), (640, 960));
            assert_eq!(art.picture(true).unwrap().dimensions(), (1280, 600));
        }
        assert_eq!(GenericArt::from_source("/home/jogador/capa.png"), None);
    }
}
