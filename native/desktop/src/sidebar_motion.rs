//! CSS transitions from ModernShell: slot .3s, rail width .28s,
//! cubic-bezier(.2,.8,.2,1), labels .15s with .08s rail delay.
use crate::sidebar::Mode;
#[derive(Clone, Copy, Debug)]
pub(crate) struct Transition {
    from: f32,
    to: f32,
    start: f64,
    duration: f64,
    delay: f64,
}
fn bezier(t: f32, a: f32, b: f32) -> f32 {
    3. * (1. - t).powi(2) * t * a + 3. * (1. - t) * t * t * b + t.powi(3)
}
/// Evaluate a CSS cubic-bezier timing curve at normalized progress.
pub fn easing(x: f32, curve: [f32; 4]) -> f32 {
    let mut low = 0.;
    let mut high = 1.;
    for _ in 0..24 {
        let t = (low + high) * 0.5;
        if bezier(t, curve[0], curve[2]) < x {
            low = t;
        } else {
            high = t;
        }
    }
    bezier((low + high) * 0.5, curve[1], curve[3])
}
impl Transition {
    pub(crate) fn fixed(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            start: 0.,
            duration: 0.,
            delay: 0.,
        }
    }
    pub(crate) fn value(self, now: f64, curve: [f32; 4]) -> f32 {
        if self.duration == 0. {
            return self.to;
        }
        let t = ((now - self.start - self.delay) / self.duration).clamp(0., 1.) as f32;
        if t == 0. {
            return self.from;
        }
        if t == 1. {
            return self.to;
        }
        self.from + (self.to - self.from) * easing(t, curve)
    }
    pub(crate) fn retarget(
        &mut self,
        to: f32,
        now: f64,
        duration: f64,
        delay: f64,
        curve: [f32; 4],
    ) {
        if self.to == to {
            return;
        }
        *self = Self {
            from: self.value(now, curve),
            to,
            start: now,
            duration,
            delay,
        };
    }
    pub(crate) fn active(self, now: f64) -> bool {
        self.from != self.to && now < self.start + self.delay + self.duration
    }
}
const WIDTH: [f32; 4] = [0.2, 0.8, 0.2, 1.];
const EASE: [f32; 4] = [0.25, 0.1, 0.25, 1.];
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub mode: Mode,
    pub peek: bool,
    pub slot: f32,
    pub width: f32,
    pub labels: f32,
    pub overlay: f32,
    pub rotation: f32,
    pub moving: bool,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            mode: Mode::Full,
            peek: false,
            slot: 232.,
            width: 232.,
            labels: 1.,
            overlay: 0.,
            rotation: 0.,
            moving: false,
        }
    }
}
#[derive(Default)]
pub struct SidebarMotion {
    state: Option<[Transition; 5]>,
}
impl SidebarMotion {
    pub fn update(&mut self, now: f64, mode: Mode, peek: bool, reduce: bool) -> Frame {
        let expanded = mode == Mode::Full || peek;
        let goals = [
            mode.slot_width(),
            if mode == Mode::Rail && peek {
                252.
            } else {
                mode.slot_width()
            },
            if expanded { 1. } else { 0. },
            if mode == Mode::Rail && peek { 1. } else { 0. },
            if mode == Mode::Rail { 180. } else { 0. },
        ];
        let state = self
            .state
            .get_or_insert_with(|| goals.map(Transition::fixed));
        for i in 0..5 {
            if reduce {
                state[i] = Transition::fixed(goals[i]);
            } else {
                state[i].retarget(
                    goals[i],
                    now,
                    if i == 0 || i == 4 {
                        0.3
                    } else if i == 2 {
                        0.15
                    } else {
                        0.28
                    },
                    if i == 2 && mode == Mode::Rail {
                        0.08
                    } else {
                        0.
                    },
                    if i == 2 || i == 4 { EASE } else { WIDTH },
                );
            }
        }
        Frame {
            mode,
            peek,
            slot: state[0].value(now, WIDTH),
            width: state[1].value(now, WIDTH),
            labels: state[2].value(now, EASE),
            overlay: state[3].value(now, WIDTH),
            rotation: state[4].value(now, EASE),
            moving: state.iter().any(|t| t.active(now)),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn initial_layout_snaps_and_has_no_idle_animation() {
        let mut m = SidebarMotion::default();
        let f = m.update(0., Mode::Rail, false, false);
        assert_eq!(f.width, 76.);
        assert!(!f.moving);
    }
    #[test]
    fn peek_leaves_the_page_slot_fixed_and_uses_original_delay() {
        let mut m = SidebarMotion::default();
        m.update(0., Mode::Rail, false, false);
        m.update(1., Mode::Rail, true, false);
        let f = m.update(1.04, Mode::Rail, true, false);
        assert_eq!(f.slot, 76.);
        assert!(f.width > 76. && f.width < 252.);
        assert_eq!(f.labels, 0.);
        let f = m.update(1.28, Mode::Rail, true, false);
        assert_eq!(f.width, 252.);
        assert_eq!(f.labels, 1.);
        assert!(!f.moving);
    }
    #[test]
    fn rapid_reversal_starts_at_current_width_without_jumping() {
        let mut m = SidebarMotion::default();
        m.update(0., Mode::Rail, false, false);
        m.update(1., Mode::Rail, true, false);
        let before = m.update(1.1, Mode::Rail, true, false);
        let after = m.update(1.1, Mode::Rail, false, false);
        assert!((before.width - after.width).abs() < 0.001);
        let end = m.update(2., Mode::Rail, false, false);
        assert_eq!(end.width, 76.);
        assert!(!end.moving);
    }
    #[test]
    fn reduced_motion_cancels_in_flight_transition() {
        let mut m = SidebarMotion::default();
        m.update(0., Mode::Rail, false, false);
        m.update(1., Mode::Full, false, false);
        let f = m.update(1.01, Mode::Full, false, true);
        assert_eq!(f.slot, 232.);
        assert_eq!(f.width, 232.);
        assert!(!f.moving);
    }
    #[test]
    fn slot_animation_finishes_at_three_hundred_milliseconds() {
        let mut m = SidebarMotion::default();
        m.update(0., Mode::Full, false, false);
        m.update(1., Mode::Rail, false, false);
        assert!(m.update(1.29, Mode::Rail, false, false).moving);
        assert!(!m.update(1.31, Mode::Rail, false, false).moving);
    }
}

#[cfg(test)]
mod rotation_tests {
    use super::*;
    #[test]
    fn toggle_rotates_for_300ms_without_expanding_the_page_slot_on_peek() {
        let mut m = SidebarMotion::default();
        assert_eq!(m.update(0., Mode::Full, false, false).rotation, 0.);
        m.update(1., Mode::Rail, false, false);
        let f = m.update(1.15, Mode::Rail, true, false);
        assert!(f.rotation > 0. && f.rotation < 180.);
        let f = m.update(1.31, Mode::Rail, true, false);
        assert_eq!(f.rotation, 180.);
        assert_eq!(f.slot, 76.);
    }
}

#[cfg(test)]
mod logical_state_tests {
    use super::*;
    #[test]
    fn peek_state_is_available_before_width_animation_moves() {
        let mut motion = SidebarMotion::default();
        motion.update(0., Mode::Rail, false, false);
        let opening = motion.update(1., Mode::Rail, true, false);
        assert_eq!(opening.width, 76.);
        assert_eq!(opening.mode, Mode::Rail);
        assert!(opening.peek);
        let closing = motion.update(1.1, Mode::Rail, false, false);
        assert!(closing.width > 76.);
        assert!(!closing.peek);
    }
}
