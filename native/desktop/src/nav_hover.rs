//! Modern CSS: background .15s ease; icon transform .18s ease.
use crate::sidebar_motion::Transition;
use std::collections::HashMap;
const COLOR: [f32; 4] = [0.25, 0.1, 0.25, 1.];
const ICON: [f32; 4] = [0.25, 0.1, 0.25, 1.];
#[derive(Default)]
pub struct NavHover {
    items: HashMap<String, [Transition; 2]>,
}
#[derive(Clone, Copy, Default)]
pub struct HoverFrame {
    pub background: f32,
    pub scale: f32,
}
impl NavHover {
    pub fn sample(&mut self, id: &str, hover: bool, now: f64, reduce: bool) -> HoverFrame {
        let state = self
            .items
            .entry(id.into())
            .or_insert([Transition::fixed(0.); 2]);
        for (index, curve, duration) in [(0, COLOR, 0.15), (1, ICON, 0.18)] {
            if reduce {
                state[index] = Transition::fixed(if hover { 1. } else { 0. });
            } else {
                state[index].retarget(if hover { 1. } else { 0. }, now, duration, 0., curve);
            }
        }
        HoverFrame {
            background: state[0].value(now, COLOR),
            scale: 1. + 0.06 * state[1].value(now, ICON),
        }
    }
    /// Color transitions preserve the interactive element's identity while painting.
    pub fn sample_color(
        &mut self,
        id: &str,
        active: bool,
        now: f64,
        reduce: bool,
        duration: f64,
    ) -> f32 {
        let states = self
            .items
            .entry(id.into())
            .or_insert([Transition::fixed(0.); 2]);
        if reduce {
            states[0] = Transition::fixed(if active { 1. } else { 0. });
        } else {
            states[0].retarget(if active { 1. } else { 0. }, now, duration, 0., ICON);
        }
        states[0].value(now, ICON)
    }
    pub fn moving(&self, now: f64) -> bool {
        self.items.values().any(|s| s.iter().any(|t| t.active(now)))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hover_reversal_starts_at_current_value() {
        let mut m = NavHover::default();
        m.sample("library", true, 0., false);
        let before = m.sample("library", true, 0.09, false);
        let reversed = m.sample("library", false, 0.09, false);
        assert!((before.scale - reversed.scale).abs() < 1e-5);
        let end = m.sample("library", false, 0.42, false);
        assert_eq!(end.scale, 1.);
        assert_eq!(end.background, 0.);
        assert!(!m.moving(0.42));
    }
    #[test]
    fn icon_scale_uses_original_css_duration_and_does_not_restart_while_hovered() {
        let mut motion = NavHover::default();
        assert_eq!(motion.sample("icon", true, 0., false).scale, 1.);
        let middle = motion.sample("icon", true, 0.09, false).scale;
        assert!(middle > 1.04 && middle < 1.06);
        assert_eq!(motion.sample("icon", true, 0.18, false).scale, 1.06);
        assert_eq!(motion.sample("icon", true, 0.36, false).scale, 1.06);
        assert!(!motion.moving(0.36));
        motion.sample("icon", false, 0.36, false);
        assert_eq!(motion.sample("icon", false, 0.55, false).scale, 1.);
        assert!(!motion.moving(0.55));
    }
    #[test]
    fn reduced_motion_snaps_and_stops_repainting() {
        let mut m = NavHover::default();
        let f = m.sample("library", true, 0., true);
        assert_eq!(f.scale, 1.06);
        assert_eq!(f.background, 1.);
        assert!(!m.moving(0.));
    }
}

/// NavSubtitle.tsx and modern-subtitle-pan: distance in CSS pixels.
pub fn subtitle_pan(distance: f32, elapsed: f64) -> (f32, f32) {
    if !distance.is_finite() || distance <= 1. || !elapsed.is_finite() {
        return (0., 1.);
    }
    let duration = (distance as f64 / 24. + 2.5).max(5.);
    let t = (elapsed.max(0.) % duration / duration) as f32;
    if t <= 0.15 {
        (0., 1.)
    } else if t <= 0.78 {
        (-distance * (t - 0.15) / 0.63, 1.)
    } else if t <= 0.90 {
        (-distance, 1.)
    } else if t <= 0.94 {
        (-distance, 1. - (t - 0.90) / 0.04)
    } else if t <= 0.9401 {
        (-distance * (1. - (t - 0.94) / 0.0001), 0.)
    } else {
        (0., (t - 0.9401) / 0.0599)
    }
}
#[cfg(test)]
mod subtitle_tests {
    use super::subtitle_pan;
    #[test]
    fn short_text_and_invalid_measurements_stay_still() {
        for distance in [0., 1., f32::NAN, f32::INFINITY] {
            assert_eq!(subtitle_pan(distance, 8.), (0., 1.));
        }
    }
    #[test]
    fn long_text_waits_and_returns_without_a_visible_jump() {
        assert_eq!(subtitle_pan(120., 1.), (0., 1.));
        let (x, alpha) = subtitle_pan(120., 6.);
        assert_eq!(x, -120.);
        assert_eq!(alpha, 1.);
        let (_, alpha) = subtitle_pan(120., 7.05);
        assert!(alpha < 0.001);
        assert_eq!(subtitle_pan(120., 7.5), (0., 1.));
    }
}

#[cfg(test)]
mod titlebar_tests {
    use super::*;
    #[test]
    fn rapid_color_reversal_preserves_current_value_and_ends_without_idle_redraws() {
        let mut motion = NavHover::default();
        assert_eq!(
            motion.sample_color("titlebar-credits", false, 0., false, 0.15),
            0.
        );
        motion.sample_color("titlebar-credits", true, 0.01, false, 0.15);
        let before = motion.sample_color("titlebar-credits", true, 0.06, false, 0.15);
        let reversed = motion.sample_color("titlebar-credits", false, 0.06, false, 0.15);
        assert_eq!(before, reversed);
        assert_eq!(
            motion.sample_color("titlebar-credits", false, 0.3, false, 0.15),
            0.
        );
        assert!(!motion.moving(0.3));
        assert_eq!(
            motion.sample_color("titlebar-credits", true, 0.4, true, 0.15),
            1.
        );
        assert!(!motion.moving(0.4));
    }
}

/// ModOptionSwitch rail: left .18s ease-in-out, initialized at its actual state.
#[derive(Default)]
pub struct RailMotion {
    states: HashMap<String, Transition>,
}
impl RailMotion {
    pub fn sample(&mut self, id: &str, enabled: bool, now: f64, reduced: bool) -> f32 {
        let target = if enabled { 1. } else { 0. };
        let state = self
            .states
            .entry(id.into())
            .or_insert_with(|| Transition::fixed(target));
        if reduced {
            *state = Transition::fixed(target);
        } else {
            state.retarget(target, now, 0.18, 0., [0.42, 0., 0.58, 1.]);
        }
        state.value(now, [0.42, 0., 0.58, 1.])
    }
    pub fn moving(&self, now: f64) -> bool {
        self.states.values().any(|s| s.active(now))
    }
}
