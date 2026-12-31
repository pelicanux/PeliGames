//! The cover in focus in the library, lifted with the light and the perspective that the covers
//! have in the window. The mouse and the right
//! stick lean it; without them it rests slightly turned to the light.
use super::{
    FullScreen,
    cards,
    library::COVERS,
    metrics::Metrics,
};
use crate::{
    scene_bridge::{CoverSurface, accent},
    state::Shell,
};
use gpui::*;
use peligames_scene::{CoverAppearance, CoverPose};
use std::sync::Arc;

/// Where the light would be pointed at without a mouse, from -1 to 1 on each side.
const REST: (f32, f32) = (0.35, -0.45);
/// How much farther the ring and the name go, to leave room for the lifted cover.
pub(super) const ROOM: f32 = 8.;

/// A frame of the lifted cover and the pose it was drawn with.
pub(super) type Frame = (Arc<RenderImage>, CoverPose);

struct Lift {
    identity: String,
    pose: CoverPose,
    /// Width of the cover before the scale of the screen, so that it leans the same on all.
    width: f32,
}

impl FullScreen {
    fn lift(&self, metrics: &Metrics) -> Option<Lift> {
        if !self.active || self.visiting || self.covered() || self.card().is_some()
            || self.launching
        {
            return None;
        }
        let target = self.library.nav.current().filter(|target| target.group == COVERS)?;
        let area = self.library.on_screen(target.area);
        let pointer = self.library.pointer.filter(|pointer| area.contains(pointer));
        let pointed = pointer.map(|pointer| {
            let from = pointer - area.center();
            (2. * (from.x / area.size.width), 2. * (from.y / area.size.height))
        });
        let (x, y) = self.pad.lean().or(pointed).unwrap_or(REST);
        Some(Lift {
            identity: self.library.focused_game()?,
            pose: CoverPose::from_pointer(x, y),
            width: f32::from(area.size.width) / metrics.scale,
        })
    }
}

impl Shell {
    /// Lifts the cover that is in focus in the mode and lets go of the one that was before.
    pub(super) fn settle_lifted_cover(&mut self, window: &Window, cx: &mut Context<Self>) {
        let metrics = Metrics::new(window.viewport_size());
        let lift = self.full_screen.read(cx).lift(&metrics);
        let Some((lift, index)) = lift.and_then(|lift| {
            let index = self.game_index(&lift.identity)?;
            // The cover of an open game is in its console.
            self.game_status(self.games[index].id()).is_none().then_some((lift, index))
        }) else {
            if self.scene.surface == CoverSurface::FullScreen
                && let Some(index) = self.scene.hovered
            {
                self.leave_cover(index, cx);
            }
            return;
        };
        let appearance = CoverAppearance {
            corner_fractions: [f32::from(cx.limit_corner(px(cards::RADIUS))) / lift.width; 4],
            card_width: lift.width,
            accent: accent(cx),
            ..Default::default()
        };
        self.lift_cover(index, lift.pose, CoverSurface::FullScreen, appearance, cx);
    }
}
