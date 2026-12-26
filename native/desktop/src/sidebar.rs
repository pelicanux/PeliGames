//! Same mode selection as ModernShell.tsx: forced rail below 760,
//! automatic rail below 1100 unless the user explicitly chose a mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Full,
    Rail,
}
impl Mode {
    pub fn for_width(width: f32, collapsed: Option<bool>) -> Self {
        if width < 760. || collapsed.unwrap_or(width < 1100.) {
            Self::Rail
        } else {
            Self::Full
        }
    }
    pub fn slot_width(self) -> f32 {
        if self == Self::Rail { 76. } else { 232. }
    }
    pub fn toggle(self) -> Option<bool> {
        Some(self == Self::Full)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_mode_matches_original_breakpoints() {
        assert_eq!(Mode::for_width(1099., None), Mode::Rail);
        assert_eq!(Mode::for_width(1100., None), Mode::Full);
    }
    #[test]
    fn explicit_choice_survives_resize_but_narrow_window_forces_rail() {
        assert_eq!(Mode::for_width(900., Some(false)), Mode::Full);
        assert_eq!(Mode::for_width(759., Some(false)), Mode::Rail);
        assert_eq!(Mode::for_width(1500., Some(true)), Mode::Rail);
    }
    #[test]
    fn toggle_uses_mode_not_hover_expansion() {
        assert_eq!(Mode::Rail.toggle(), Some(false));
        assert_eq!(Mode::Full.toggle(), Some(true));
    }
}
