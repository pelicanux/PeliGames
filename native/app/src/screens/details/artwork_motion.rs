//! modern-details-art: height 420ms cubic-bezier(.22,.61,.36,1), top anchored.
const DURATION: f64 = 0.420;
const CURVE: [f32; 4] = [0.22, 0.61, 0.36, 1.];

#[derive(Default)]
pub(crate) struct Height {
    transition: Option<Transition>,
}
struct Transition {
    from: f32,
    target: f32,
    started: f64,
}
#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub height: f32,
    pub moving: bool,
}
impl Transition {
    fn sample(&self, now: f64) -> Frame {
        let t = ((now - self.started) / DURATION).clamp(0., 1.) as f32;
        let moving = self.from != self.target && t < 1.;
        let eased = if t <= 0. {
            0.
        } else if t >= 1. {
            1.
        } else {
            peligames_desktop::sidebar_motion::easing(t, CURVE)
        };
        Frame {
            height: self.from + (self.target - self.from) * eased,
            moving,
        }
    }
}
impl Height {
    pub fn sample(&mut self, target: f32, now: f64, reduced: bool) -> Frame {
        if !target.is_finite() || target <= 0. {
            return self
                .transition
                .as_ref()
                .map(|t| t.sample(now))
                .unwrap_or(Frame {
                    height: 0.,
                    moving: false,
                });
        }
        if let Some(previous) = self.transition.as_ref() {
            let current = previous.sample(now);
            if reduced {
                self.transition = Some(Transition {
                    from: target,
                    target,
                    started: now,
                });
            } else if (previous.target - target).abs() > f32::EPSILON {
                // A resize or another tab can interrupt the transition. Start at
                // the currently displayed height, never at the previous target.
                self.transition = Some(Transition {
                    from: current.height,
                    target,
                    started: now,
                });
            }
        } else {
            // First layout has no old height to animate from (same as CSS).
            self.transition = Some(Transition {
                from: target,
                target,
                started: now,
            });
        }
        self.transition.as_ref().unwrap().sample(now)
    }
}

#[cfg(test)]
mod tests {
    use super::Height;
    #[test]
    fn first_layout_is_immediate_and_resize_finishes_in_420ms() {
        let mut h = Height::default();
        assert_eq!(h.sample(600., 0., false).height, 600.);
        assert_eq!(h.sample(900., 1., false).height, 600.);
        let middle = h.sample(900., 1.21, false);
        assert!(middle.moving && middle.height > 750. && middle.height < 900.);
        assert_eq!(h.sample(900., 1.421, false).height, 900.);
        assert!(!h.sample(900., 2., false).moving);
    }
    #[test]
    fn rapid_tab_change_reverses_without_jumping_or_restarting_each_frame() {
        let mut h = Height::default();
        h.sample(600., 0., false);
        h.sample(1000., 1., false);
        let before = h.sample(1000., 1.1, false);
        let reversed = h.sample(500., 1.1, false);
        assert_eq!(before.height, reversed.height);
        assert!(h.sample(500., 1.2, false).height < before.height);
        assert_eq!(h.sample(500., 1.521, false).height, 500.);
    }
    #[test]
    fn reduced_motion_snaps_and_stops_requesting_frames() {
        let mut h = Height::default();
        h.sample(600., 0., false);
        h.sample(1000., 1., false);
        let frame = h.sample(800., 1.1, true);
        assert_eq!(frame.height, 800.);
        assert!(!frame.moving);
    }
}
