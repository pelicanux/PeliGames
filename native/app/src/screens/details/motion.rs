//! GameDetailsOverlay opacity and the original per-control CSS transitions.
use super::*;
#[derive(Default)]
pub(super) struct Motion {
    pub opened: Option<std::time::Instant>,
    pub play_arcade: super::play_arcade::Arcade,
    pub play_hover_since: Option<std::time::Instant>,
    pub closing: Option<std::time::Instant>,
    pub browsing: Option<(bool, std::time::Instant)>,
    hovered: std::collections::BTreeSet<String>,
    colors: std::cell::RefCell<peligames_desktop::nav_hover::NavHover>,
}
impl Shell {
    pub(super) fn set_browsing(&mut self, active: bool) {
        self.details_runtime.motion.browsing = Some((active, std::time::Instant::now()));
    }
    pub(super) fn addon_browsing_amount(&self, window: &Window) -> f32 {
        let Some((active, since)) = self.details_runtime.motion.browsing else {
            return if self.tab == GameTab::Addon && self.details_runtime.addon_fullscreen {
                1.
            } else {
                0.
            };
        };
        if self.preferences.reduce_motion || cfg!(test) {
            return if active { 1. } else { 0. };
        }
        let t = (since.elapsed().as_secs_f32() / 0.36).clamp(0., 1.);
        if t < 1. {
            window.request_animation_frame();
        }
        // Matches CSS cubic-bezier(.2, .8, .2, 1) ease-out curve.
        let eased = 1. - (1. - t).powi(3);
        if active { eased } else { 1. - eased }
    }
    pub(super) fn set_detail_hover(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
        if on {
            self.details_runtime.motion.hovered.insert(id.into());
        } else {
            self.details_runtime.motion.hovered.remove(id);
        }
        cx.notify();
    }
    pub(super) fn detail_hover_amount(&self, id: &str, duration: f64) -> f32 {
        self.detail_selection_amount(
            id,
            self.details_runtime.motion.hovered.contains(id),
            duration,
        )
    }
    pub(super) fn detail_selection_amount(&self, id: &str, selected: bool, duration: f64) -> f32 {
        self.details_runtime
            .motion
            .colors
            .borrow_mut()
            .sample_color(
                id,
                selected,
                self.animation_epoch.elapsed().as_secs_f64(),
                self.preferences.reduce_motion,
                duration,
            )
    }
    pub(super) fn details_exit_finished(&self) -> bool {
        self.details_runtime
            .motion
            .closing
            .is_some_and(|t| self.preferences.reduce_motion || t.elapsed().as_secs_f32() >= 0.18)
    }
    pub(super) fn details_opacity(&self, window: &Window) -> f32 {
        let motion = &self.details_runtime.motion;
        let mut opacity = 1.;
        if !self.preferences.reduce_motion && !cfg!(test) {
            if let Some(t) = motion.closing {
                opacity = 1. - (t.elapsed().as_secs_f32() / 0.18).min(1.);
            } else if let Some(t) = motion.opened {
                opacity = (t.elapsed().as_secs_f32() / 0.18).min(1.);
            }
            if opacity < 1. {
                window.request_animation_frame();
            }
        }
        if self.details_runtime.workspace.rail_motion.moving() && !self.preferences.reduce_motion {
            window.request_animation_frame();
        }
        if motion
            .colors
            .borrow()
            .moving(self.animation_epoch.elapsed().as_secs_f64())
        {
            window.request_animation_frame();
        }
        opacity
    }
}

/// Interpolate CSS RGBA values, rather than stacking two translucent fills.
pub(super) fn mix(from: Rgba, to: Rgba, t: f32) -> Rgba {
    Rgba {
        r: from.r + (to.r - from.r) * t,
        g: from.g + (to.g - from.g) * t,
        b: from.b + (to.b - from.b) * t,
        a: from.a + (to.a - from.a) * t,
    }
}
