//! The size that the window of the launcher had the last time.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// Whether the next window opens as the last one was.
    pub remember: bool,
    /// Width and height while it does not fill the screen.
    pub size: Option<(f32, f32)>,
    pub maximized: bool,
}

impl Preferences {
    /// The size to open with, between the `least` and the `most` that the window may have.
    pub fn opening(&self, least: (f32, f32), most: Option<(f32, f32)>) -> Option<(f32, f32)> {
        let (width, height) = self.size.filter(|_| self.remember)?;
        let most = most.unwrap_or((f32::MAX, f32::MAX));
        let within = |own: f32, least: f32, most: f32| own.min(most).max(least);
        Some((within(width, least.0, most.0), within(height, least.1, most.1)))
    }
}

#[cfg(test)]
mod tests {
    use super::Preferences;

    #[test]
    fn the_size_fits_in_the_screen_and_is_used_only_when_asked() {
        let mut own = Preferences { remember: true, size: Some((3000., 300.)), maximized: false };
        let least = (960., 640.);
        assert_eq!(own.opening(least, Some((1920., 1080.))), Some((1920., 640.)));
        assert_eq!(own.opening(least, None), Some((3000., 640.)));
        own.remember = false;
        assert_eq!(own.opening(least, None), None);
    }
}
