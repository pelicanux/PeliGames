//! From a cover that is held, or a button, to the start of its game: the time it is held, the
//! flight to the middle of the window and the pause to cancel it. `launch_effect` draws it.
use super::{artwork, launch_effect::sample_cover_shards, model};
use crate::{
    screens::{Route, details::cover_flight::has_valid_bounds},
    state::Shell,
};
use gpui::{prelude::*, *};
use peligames_desktop::{achievements::Deed, interface::LaunchEffect, library::LibraryGame};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

pub const HOLD_FEEDBACK_DELAY: Duration = Duration::from_millis(250);
pub const HOLD_ANIMATION_DURATION: Duration = Duration::from_millis(1200);
pub const HOLD_MOVE_THRESHOLD: f32 = 10.0;
pub const TELEPORT_DELAY_SHORT: Duration = Duration::from_millis(3500);
pub const TELEPORT_DELAY_LONG: Duration = Duration::from_millis(4050);

pub fn teleport_delay_for(effect: LaunchEffect) -> Duration {
    match effect {
        LaunchEffect::Smooth | LaunchEffect::Penguin | LaunchEffect::Shrink => TELEPORT_DELAY_SHORT,
        _ => TELEPORT_DELAY_LONG,
    }
}

pub struct CoverHold {
    pub index: usize,
    pub identity: String,
    pub game: LibraryGame,
    pub effect: LaunchEffect,
    pub is_running: bool,
    pub start_pos: Point<Pixels>,
    pub started_at: Instant,
    pub feedback_active: bool,
    pub source_bounds: Bounds<Pixels>,
    pub source_radius: f32,
    pub generation: u64,
    pub _task: Option<Task<()>>,
}

/// Where a cover leaves from on its way to the middle of the window.
#[derive(Clone)]
pub struct Source {
    pub bounds: Bounds<Pixels>,
    pub radius: f32,
    /// What its back shows, when it leaves turned over.
    pub back: Option<Arc<RenderImage>>,
}

pub struct LaunchTeleport {
    pub generation: u64,
    pub identity: String,
    pub game: LibraryGame,
    pub effect: LaunchEffect,
    pub source: Source,
    pub delay: Duration,
    pub started_at: Instant,
    pub landed_at: Option<Instant>,
    pub shard_colors: Vec<u32>,
    pub cancel_focus: FocusHandle,
    pub _task: Option<Task<()>>,
}

impl Shell {
    pub(crate) fn effective_launch_effect(&self) -> LaunchEffect {
        self.preferences
            .interface
            .effective_effect(self.discord_entitled())
    }

    pub(crate) fn begin_cover_hold(
        &mut self,
        index: usize,
        start_pos: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(game) = self.games.get(index) else {
            return;
        };
        let source_bounds =
            self.portrait_bounds(&model::identity(game)).unwrap_or(Bounds {
                origin: point(
                    px(f32::from(start_pos.x) - 80.0),
                    px(f32::from(start_pos.y) - 120.0),
                ),
                size: size(px(160.0), px(240.0)),
            });
        let source_radius = (16.0 * self.preferences.scale - 1.0).max(0.0);
        self.hold_cover(index, start_pos, source_bounds, source_radius, cx);
    }

    /// Where the library of the window has the cover of a game.
    fn portrait_bounds(&self, identity: &str) -> Option<Bounds<Pixels>> {
        let bounds = self.library_runtime.portrait_bounds.borrow();
        bounds.get(identity).copied().filter(|&b| has_valid_bounds(b))
    }

    /// Whether the games can be started from where they are shown now: the library of the window
    /// or the full-screen mode.
    fn covers_answer(&self, cx: &App) -> bool {
        (self.route == Route::Library || self.full_screen.read(cx).shows_library())
            && self.launch_teleport.is_none()
            && !self.installation_busy
            && !self.library_mutation_busy()
    }

    /// Starts holding the cover that is at `source_bounds` in the window.
    pub(crate) fn hold_cover(
        &mut self,
        index: usize,
        start_pos: Point<Pixels>,
        source_bounds: Bounds<Pixels>,
        source_radius: f32,
        cx: &mut Context<Self>,
    ) {
        self.suppress_hold_click = None;
        if !self.covers_answer(cx) {
            return;
        }
        let Some(game) = self.games.get(index).cloned() else {
            return;
        };
        if !game.is_launchable() {
            return;
        }
        let effect = self.effective_launch_effect();
        if effect == LaunchEffect::Disabled {
            return;
        }
        self.cancel_cover_hold(cx);
        let identity = model::identity(&game);
        let is_running = self.game_status(game.id()) == Some("running");
        let generation = self.launch_effect_generation.wrapping_add(1);
        self.launch_effect_generation = generation;

        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HOLD_FEEDBACK_DELAY).await;
            let active = this
                .update(cx, |s, cx| {
                    let Some(hold) = s.cover_hold.as_mut() else {
                        return false;
                    };
                    if hold.generation != generation {
                        return false;
                    }
                    hold.feedback_active = true;
                    s.suppress_hold_click = Some(hold.index);
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !active {
                return;
            }
            cx.background_executor()
                .timer(HOLD_ANIMATION_DURATION)
                .await;
            let _ = this.update(cx, |s, cx| {
                s.complete_cover_hold(generation, cx);
            });
        });

        self.cover_hold = Some(CoverHold {
            index,
            identity,
            game,
            effect,
            is_running,
            start_pos,
            started_at: Instant::now(),
            feedback_active: false,
            source_bounds,
            source_radius,
            generation,
            _task: Some(task),
        });
    }

    pub(crate) fn maybe_cancel_hold_on_move(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(hold) = self.cover_hold.as_ref() else {
            return;
        };
        let dx = f32::from(pos.x - hold.start_pos.x);
        let dy = f32::from(pos.y - hold.start_pos.y);
        if (dx * dx + dy * dy).sqrt() >= HOLD_MOVE_THRESHOLD {
            self.cancel_cover_hold(cx);
        }
    }

    pub(crate) fn cancel_cover_hold(&mut self, cx: &mut Context<Self>) {
        if self.cover_hold.take().is_some() {
            cx.notify();
        }
    }

    pub(crate) fn take_suppressed_hold_click(&mut self, index: usize) -> bool {
        if self.suppress_hold_click == Some(index) {
            self.suppress_hold_click = None;
            return true;
        }
        false
    }

    pub(crate) fn complete_cover_hold(&mut self, generation: u64, cx: &mut Context<Self>) {
        let Some(hold) = self.cover_hold.as_ref() else {
            return;
        };
        if hold.generation != generation {
            return;
        }
        let hold = self.cover_hold.take().expect("checked");
        if !self.covers_answer(cx) {
            cx.notify();
            return;
        }
        if hold.is_running || self.game_status(hold.game.id()).is_some() {
            self.start_or_stop_game(&hold.game, cx);
            return;
        }
        // The library may have moved under the cover since then; the mode keeps it in place.
        let moved = if self.full_screen.read(cx).is_active() {
            None
        } else {
            self.portrait_bounds(&hold.identity)
        };
        let source = Source {
            bounds: moved.unwrap_or(hold.source_bounds),
            radius: hold.source_radius,
            back: None,
        };
        self.achieve(Deed::HoldCover, cx);
        self.fly_and_start(hold.game, hold.effect, source, cx);
    }

    /// Brings the cover of a game from `source` to the middle of the window and then starts it.
    pub(crate) fn launch_from(&mut self, game: LibraryGame, source: Source, cx: &mut Context<Self>) {
        let effect = self.effective_launch_effect();
        if self.game_status(game.id()).is_some()
            || !game.is_launchable()
            || effect == LaunchEffect::Disabled
        {
            self.start_or_stop_game(&game, cx);
        } else if self.covers_answer(cx) {
            self.fly_and_start(game, effect, source, cx);
        }
    }

    fn fly_and_start(
        &mut self,
        game: LibraryGame,
        effect: LaunchEffect,
        source: Source,
        cx: &mut Context<Self>,
    ) {
        let cached_image = artwork::cached_game_cover(&game.info);
        let shard_colors = if effect == LaunchEffect::Shatter {
            sample_cover_shards(cached_image.as_deref())
        } else {
            Vec::new()
        };
        let delay = teleport_delay_for(effect);
        let cancel_focus = cx.focus_handle();
        let teleport_gen = self.launch_effect_generation.wrapping_add(1);
        self.launch_effect_generation = teleport_gen;

        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update(cx, |s, cx| {
                s.commit_launch_teleport(teleport_gen, cx);
            });
        });

        self.library_runtime.clear_pointer_hover();
        self.clear_cover();
        self.launch_teleport = Some(LaunchTeleport {
            generation: teleport_gen,
            identity: model::identity(&game),
            game,
            effect,
            source,
            delay,
            started_at: Instant::now(),
            landed_at: None,
            shard_colors,
            cancel_focus,
            _task: Some(task),
        });
        cx.notify();
    }

    pub(crate) fn cancel_launch_teleport(&mut self, cx: &mut Context<Self>) -> bool {
        if self.launch_teleport.take().is_some() {
            self.launch_effect_generation = self.launch_effect_generation.wrapping_add(1);
            cx.notify();
            return true;
        }
        false
    }

    pub(crate) fn commit_launch_teleport(&mut self, generation: u64, cx: &mut Context<Self>) {
        let Some(tp) = self.launch_teleport.as_ref() else {
            return;
        };
        if tp.generation != generation {
            return;
        }
        let tp = self.launch_teleport.take().expect("checked");
        self.start_or_stop_game(&tp.game, cx);
        cx.notify();
    }

    pub(crate) fn advance_launch_effects(&mut self, window: &mut Window) {
        if let Some(hold) = &self.cover_hold
            && hold.feedback_active
        {
            window.request_animation_frame();
        }
        if let Some(tp) = self.launch_teleport.as_mut() {
            if tp.landed_at.is_none() {
                let transition_secs = if self.preferences.reduce_motion {
                    0.0
                } else {
                    match tp.effect {
                        LaunchEffect::Shatter => 1.05,
                        LaunchEffect::Particles | LaunchEffect::Aquarium => 0.95,
                        LaunchEffect::Freeze => 0.90,
                        LaunchEffect::Shrink | LaunchEffect::Smooth | LaunchEffect::Penguin => 0.50,
                        LaunchEffect::Disabled => 0.50,
                    }
                };
                if tp.started_at.elapsed().as_secs_f32() >= transition_secs {
                    tp.landed_at = Some(Instant::now());
                }
            }
            window.request_animation_frame();
        }
    }

    pub(crate) fn active_hold_for(&self, game: &LibraryGame) -> Option<(LaunchEffect, f32)> {
        let hold = self.cover_hold.as_ref()?;
        if !hold.feedback_active || hold.identity != model::identity(game) {
            return None;
        }
        let anim_elapsed = hold
            .started_at
            .elapsed()
            .saturating_sub(HOLD_FEEDBACK_DELAY)
            .as_secs_f32();
        let progress = (anim_elapsed / HOLD_ANIMATION_DURATION.as_secs_f32()).clamp(0.0, 1.0);
        Some((hold.effect, progress))
    }

    pub(crate) fn is_cover_launched_away(&self, game: &LibraryGame) -> bool {
        self.launch_teleport
            .as_ref()
            .is_some_and(|tp| tp.identity == model::identity(game))
    }
}
