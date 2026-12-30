//! Pictures kept in memory up to a size: the ones that were not seen for the longest go first, and
//! what the last drawing used always stays.
use gpui::RenderImage;
use std::{cell::Cell, collections::HashMap, hash::Hash, sync::Arc};

struct Kept {
    picture: Arc<RenderImage>,
    bytes: usize,
    /// The turn in which it was last used.
    used: Cell<u64>,
}

pub struct PictureCache<K> {
    kept: HashMap<K, Kept>,
    /// Goes on with each `trim`, which comes before each drawing.
    turn: u64,
}

impl<K> Default for PictureCache<K> {
    fn default() -> Self {
        Self { kept: HashMap::new(), turn: 0 }
    }
}

fn bytes_of(picture: &RenderImage) -> usize {
    (0..picture.frame_count()).filter_map(|frame| picture.as_bytes(frame)).map(<[u8]>::len).sum()
}

impl<K: Clone + Eq + Hash> PictureCache<K> {
    pub fn get(&self, key: &K) -> Option<&Arc<RenderImage>> {
        let kept = self.kept.get(key)?;
        kept.used.set(self.turn);
        Some(&kept.picture)
    }

    pub fn contains(&self, key: &K) -> bool {
        self.kept.contains_key(key)
    }

    pub fn insert(&mut self, key: K, picture: Arc<RenderImage>) {
        let bytes = bytes_of(&picture);
        self.kept.insert(key, Kept { picture, bytes, used: Cell::new(self.turn) });
    }

    /// Takes out the ones that `goes` tells.
    #[must_use = "their textures have to be dropped"]
    pub fn take(&mut self, goes: impl Fn(&K) -> bool) -> Vec<Arc<RenderImage>> {
        self.kept.extract_if(|key, _| goes(key)).map(|(_, kept)| kept.picture).collect()
    }

    /// Takes out what goes past `limit` bytes. Call it before each drawing.
    #[must_use = "their textures have to be dropped"]
    pub fn trim(&mut self, limit: usize) -> Vec<(K, Arc<RenderImage>)> {
        let turn = self.turn;
        self.turn += 1;
        let mut whole: usize = self.kept.values().map(|kept| kept.bytes).sum();
        if whole <= limit {
            return vec![];
        }
        let idle = self.kept.iter().filter(|(_, kept)| kept.used.get() < turn);
        let mut idle: Vec<_> = idle.map(|(key, kept)| (kept.used.get(), key.clone())).collect();
        idle.sort_unstable_by_key(|(used, _)| *used);
        let mut gone = vec![];
        for (_, key) in idle {
            if whole <= limit {
                break;
            }
            if let Some(kept) = self.kept.remove(&key) {
                whole -= kept.bytes;
                gone.push((key, kept.picture));
            }
        }
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::PictureCache;
    use gpui::RenderImage;
    use std::sync::Arc;

    /// A picture of 400 bytes.
    fn picture() -> Arc<RenderImage> {
        let frame = image::Frame::new(image::RgbaImage::new(10, 10));
        Arc::new(RenderImage::new(smallvec::smallvec![frame]))
    }

    fn trimmed(cache: &mut PictureCache<u8>, limit: usize) -> Vec<u8> {
        cache.trim(limit).into_iter().map(|(key, _)| key).collect()
    }

    #[test]
    fn the_ones_not_seen_for_the_longest_go_first() {
        let mut cache = PictureCache::default();
        (0..4).for_each(|key| cache.insert(key, picture()));
        assert!(trimmed(&mut cache, 1600).is_empty());
        for seen in [2, 0, 3] {
            cache.get(&seen);
            assert!(trimmed(&mut cache, 1600).is_empty());
        }
        assert_eq!(trimmed(&mut cache, 900), [1, 2]);
        assert!(cache.contains(&0) && cache.contains(&3));
    }

    #[test]
    fn what_was_just_drawn_stays_even_past_the_limit() {
        let mut cache = PictureCache::default();
        (0..3).for_each(|key| cache.insert(key, picture()));
        assert!(trimmed(&mut cache, 0).is_empty());
        cache.get(&1);
        let mut gone = trimmed(&mut cache, 0);
        gone.sort_unstable();
        assert_eq!(gone, [0, 2]);
        assert_eq!(cache.take(|key| *key == 1).len(), 1);
        assert!(!cache.contains(&1));
    }
}
