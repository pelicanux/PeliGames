//! GPUI image adapter. Replace only this boundary when upstream
//! exposes Linux texture composition; the cover scene and application stay intact.
use crate::{
    cover_label::{LabelCache, LabelText},
    state::Shell,
    widgets::{cover_frame::CoverFrame, neon, palette},
};
use gpui::*;
use peligames_scene::{CoverAppearance, CoverArt, CoverFinish, CoverOverlay, CoverPlatform, CoverPose, CoverRenderer};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum CoverSurface {
    #[default]
    Library,
    Details,
    /// The grid of the full-screen mode.
    FullScreen,
}
#[derive(Default)]
pub struct CoverSceneState {
    pub renderer: Arc<Mutex<Option<CoverRenderer>>>,
    pub in_flight: bool,
    pub timer_scheduled: bool,
    pub generation: u64,
    pub latest: Option<(usize, Arc<RenderImage>, CoverPose)>,
    pub active: Option<usize>,
    pub(crate) surface: CoverSurface,
    pub hovered: Option<usize>,
    pub current_pose: CoverPose,
    pub target_pose: CoverPose,
    active_art: Option<CoverArt>,
    label: LabelCache,
    pub active_appearance: CoverAppearance,
    pub last_render_at: Option<Instant>,
    pub last_step_at: Option<Instant>,
    pub retired: Vec<Arc<RenderImage>>,
    pub bounds: Arc<Mutex<BTreeMap<usize, Bounds<Pixels>>>>,
    pub pending: Option<(usize, CoverArt, CoverPose, CoverAppearance)>,
}
impl CoverSceneState {
    /// What is drawn now of the cover at `index`, when it is the one lifted on `surface`.
    pub(crate) fn frame(&self, index: usize, surface: CoverSurface) -> Option<(Arc<RenderImage>, CoverPose)> {
        let (drawn, image, pose) = self.latest.as_ref()?;
        let current = *drawn == index && self.active == Some(index) && self.surface == surface;
        current.then(|| (image.clone(), *pose))
    }

    /// Whether the picture of the lifted cover already has the name of the game.
    pub(crate) fn has_label(&self) -> bool {
        matches!(self.active_art, Some(CoverArt::Generic(_, Some(_))))
    }
}
impl Shell {
    pub fn clear_cover(&mut self) {
        self.scene.generation = self.scene.generation.wrapping_add(1);
        self.scene.timer_scheduled = false;
        self.scene.active = None;
        self.scene.hovered = None;
        self.scene.pending = None;
        self.scene.active_art = None;
        self.scene.last_step_at = None;
        self.scene.current_pose = CoverPose::default();
        self.scene.target_pose = CoverPose::default();
        if let Some((_, image, _)) = self.scene.latest.take() {
            self.scene.retired.push(image);
        }
    }
    pub fn enter_cover(&mut self, index: usize, position: Point<Pixels>, cx: &mut Context<Self>) {
        if !self.preferences.cover_tilt || self.preferences.reduce_motion {
            return;
        }
        if self.scene.active == Some(index) && self.scene.hovered == Some(index) {
            return;
        }
        let bounds = self
            .scene
            .bounds
            .lock()
            .ok()
            .and_then(|b| b.get(&index).copied());
        if let Some(bounds) = bounds {
            let entry = if bounds.contains(&position) {
                position
            } else {
                bounds.center()
            };
            self.request_cover(index, entry, cx);
        }
    }
    pub fn leave_cover(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.scene.hovered == Some(index) {
            self.scene.hovered = None;
        }
        if self.scene.active != Some(index) {
            return;
        }
        let Some(art) = self.scene.active_art.clone() else {
            self.clear_cover();
            return;
        };
        let now = Instant::now();
        let dt = self
            .scene
            .last_step_at
            .map_or(0.016, |at| now.duration_since(at).as_secs_f32());
        self.scene.last_step_at = Some(now);
        self.scene.target_pose = CoverPose::default();
        let next = self
            .scene
            .current_pose
            .step_with_dt(self.scene.target_pose, dt, false);
        self.scene.current_pose = next;
        if next.is_at_rest() {
            self.clear_cover();
            return;
        }
        self.scene.pending = Some((index, art, next, self.scene.active_appearance));
        self.render_pending_cover(cx);
    }
    pub fn request_cover(&mut self, index: usize, position: Point<Pixels>, cx: &mut Context<Self>) {
        let bounds = self
            .scene
            .bounds
            .lock()
            .ok()
            .and_then(|b| b.get(&index).copied());
        let Some(bounds) = bounds else {
            return;
        };
        self.request_cover_at(index, position, bounds, CoverSurface::Library, cx);
    }
    pub(crate) fn request_details_cover(&mut self, index: usize, position: Point<Pixels>, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        if bounds.size.width > px(1.) && bounds.size.height > px(1.) {
            self.request_cover_at(index, position, bounds, CoverSurface::Details, cx);
        }
    }
    fn request_cover_at(&mut self, index: usize, position: Point<Pixels>, bounds: Bounds<Pixels>, surface: CoverSurface, cx: &mut Context<Self>) {
        if !self.preferences.cover_tilt || self.preferences.reduce_motion {
            return;
        }
        let Some(game) = self.games.get(index) else {
            return;
        };
        // The cover of an open game is in its console.
        if surface == CoverSurface::Library && self.game_status(game.id()).is_some() {
            return;
        }
        let card_width = f32::from(bounds.size.width).max(1.);
        let x = f32::from(position.x - bounds.origin.x) / card_width * 2. - 1.;
        let y = f32::from(position.y - bounds.origin.y) / f32::from(bounds.size.height).max(1.) * 2.
            - 1.;
        let target = CoverPose::from_pointer(x, y);
        let platform = match surface {
            CoverSurface::Library if !self.preferences.library_list => CoverPlatform::from_kind(game.platform.as_deref()),
            _ => CoverPlatform::None,
        };
        // Neon Wave shapes the library cards; the details cover is the same in every theme.
        let wave = surface == CoverSurface::Library && neon::active(cx);
        let corners = match surface {
            CoverSurface::Library if wave => neon::corners(0.),
            CoverSurface::Library => CoverFrame::of(cx)
                .map_or(px(self.library_cover_radius()), CoverFrame::corner)
                .into(),
            _ => {
                crate::screens::details::cover::details_cover_radius(card_width).into()
            }
        };
        let appearance = CoverAppearance {
            corner_fractions: [
                corners.top_left,
                corners.top_right,
                corners.bottom_right,
                corners.bottom_left,
            ]
            .map(|radius| f32::from(radius) / card_width),
            finish: if wave {
                CoverFinish::NeonWave
            } else {
                CoverFinish::Standard
            },
            card_width,
            accent: accent(cx),
            ui_scale: self.preferences.scale,
            platform,
            overlay: if surface == CoverSurface::Library {
                self.library_cover_overlay(index, cx)
            } else {
                CoverOverlay::default()
            },
        };
        self.lift_cover(index, target, surface, appearance, cx);
    }
    /// Lifts the cover at `index` towards `target`, drawn with `appearance`.
    pub(crate) fn lift_cover(&mut self, index: usize, target: CoverPose, surface: CoverSurface, appearance: CoverAppearance, cx: &mut Context<Self>) {
        if !self.preferences.cover_tilt || self.preferences.reduce_motion {
            return;
        }
        let Some(game) = self.games.get(index) else {
            return;
        };
        let picture = game
            .info
            .cover_url
            .as_deref()
            .and_then(crate::screens::library::artwork::cached_local_artwork_path);
        let art = match picture {
            Some(path) => CoverArt::Local(path),
            None => {
                let (name, width) = (&game.info.name, appearance.card_width);
                // The name is beside the covers of the list.
                let beside = surface == CoverSurface::Library && self.preferences.library_list;
                let label = LabelText::of(surface, width, self.preferences.scale)
                    .filter(|_| !beside)
                    .and_then(|text| self.scene.label.get(name, text, width, cx));
                CoverArt::Generic(peligames_scene::GenericArt::of(name), label)
            }
        };
        if self.scene.active == Some(index)
            && self.scene.surface == surface
            && self.scene.hovered == Some(index)
            && self.scene.active_art.as_ref() == Some(&art)
            && appearance == self.scene.active_appearance
            && target.is_near(self.scene.target_pose)
            && self.scene.current_pose.is_near(target)
        {
            return;
        }
        let now = Instant::now();
        let is_new_cover = self.scene.active != Some(index) || self.scene.surface != surface;
        if is_new_cover {
            self.scene.generation = self.scene.generation.wrapping_add(1);
            self.scene.timer_scheduled = false;
            if let Some((_, image, _)) = self.scene.latest.take() {
                self.scene.retired.push(image);
            }
            // Ease smoothly from rest rather than snapping most of the zoom on frame 0.
            self.scene.current_pose = CoverPose::default().step_with_dt(target, 0.016, true);
            self.scene.last_step_at = Some(now);
        }
        self.scene.surface = surface;
        self.scene.active = Some(index);
        self.scene.hovered = Some(index);
        self.scene.target_pose = target;
        self.scene.active_art = Some(art.clone());
        self.scene.active_appearance = appearance;

        // Throttle high-frequency mouse move events on the same cover to 60 FPS
        // while keeping initial cover entry responsive.
        if !is_new_cover
            && (self.scene.in_flight
                || self
                    .scene
                    .last_render_at
                    .is_some_and(|at| now.duration_since(at) < Duration::from_millis(14)))
        {
            if !self.scene.timer_scheduled && !self.scene.in_flight {
                self.schedule_next_cover_step(index, cx);
            }
            return;
        }
        if !is_new_cover {
            let dt = self
                .scene
                .last_step_at
                .map_or(0.016, |at| now.duration_since(at).as_secs_f32());
            self.scene.last_step_at = Some(now);
            self.scene.current_pose = self.scene.current_pose.step_with_dt(target, dt, true);
        }
        self.scene.last_render_at = Some(now);
        self.scene.pending = Some((index, art, self.scene.current_pose, appearance));
        self.render_pending_cover(cx);
    }
    fn library_cover_overlay(&self, index: usize, cx: &App) -> CoverOverlay {
        let Some(game) = self.games.get(index).filter(|_| !self.preferences.library_list) else {
            return CoverOverlay::default();
        };
        let hovered = self.library_runtime.hovered == Some(index);
        let running = self.library_execution.is_active(game.id());
        let overlay = CoverOverlay::library(
            &game.info.launcher,
            hovered || game.favorite,
            game.favorite,
            game.is_launchable() && (hovered || running) && !self.open_with_mods(game.id()),
            running,
            self.library_execution.is_stopping(game.id()),
        );
        let mods = self.cover_mods(game).filter(|_| hovered && !running);
        let overlay = match mods {
            Some(button) => {
                overlay.with_mods(button.enabled, self.library_runtime.mods.points_at(index))
            }
            None => overlay,
        };
        if neon::active(cx) {
            overlay.without_launcher()
        } else {
            overlay
        }
    }

    pub(crate) fn sync_library_cover_overlay(&mut self, cx: &mut Context<Self>) {
        if self.scene.surface != CoverSurface::Library {
            return;
        }
        let (Some(index), Some(art)) = (self.scene.active, self.scene.active_art.clone()) else {
            return;
        };
        let overlay = self.library_cover_overlay(index, cx);
        if self.scene.active_appearance.overlay != overlay {
            self.scene.active_appearance.overlay = overlay;
            self.scene.pending = Some((index, art, self.scene.current_pose, self.scene.active_appearance));
            self.render_pending_cover(cx);
        }
    }

    pub(crate) fn render_pending_cover(&mut self, cx: &mut Context<Self>) {
        if self.scene.in_flight {
            return;
        }
        let Some((index, art, pose, appearance)) = self.scene.pending.take() else {
            return;
        };
        self.scene.in_flight = true;
        self.scene.last_render_at = Some(Instant::now());
        let renderer = self.scene.renderer.clone();
        let generation = self.scene.generation;
        let render = cx.background_executor().spawn(async move {
            let mut renderer = renderer.lock().map_err(|e| e.to_string())?;
            if renderer.is_none() {
                *renderer = Some(CoverRenderer::new()?);
            }
            renderer
                .as_mut()
                .ok_or("Missing cover renderer")?
                .render(&art, pose, appearance)
        });
        cx.spawn(async move |this, cx| {
            let result = render.await;
            let _ = this.update(cx, |s, cx| {
                s.scene.in_flight = false;
                if s.scene.generation != generation {
                    s.render_pending_cover(cx);
                    return;
                }
                match result {
                    Ok(frame) => {
                        if s.scene.active == Some(index) {
                            if let Some(bytes) =
                                image::RgbaImage::from_raw(frame.width, frame.height, frame.bgra)
                            {
                                let image = Arc::new(RenderImage::new(smallvec::smallvec![
                                    image::Frame::new(bytes)
                                ]));
                                if let Some((_, old, _)) =
                                    s.scene.latest.replace((index, image, pose))
                                {
                                    s.scene.retired.push(old);
                                }
                            }
                            if s.scene.pending.is_none() && !s.scene.timer_scheduled {
                                if !s.scene.current_pose.is_near(s.scene.target_pose) {
                                    s.schedule_next_cover_step(index, cx);
                                } else if s.scene.hovered.is_none() {
                                    s.clear_cover();
                                }
                            }
                        }
                    }
                    Err(error) => {
                        s.preferences.cover_tilt = false;
                        s.scene.pending = None;
                        s.message = Some(format!("A prévia 3D foi desativada: {error}"));
                    }
                }
                cx.notify();
                s.render_pending_cover(cx);
            });
        })
        .detach();
    }
    fn schedule_next_cover_step(&mut self, index: usize, cx: &mut Context<Self>) {
        self.scene.timer_scheduled = true;
        let generation = self.scene.generation;
        let timer = cx.background_executor().timer(Duration::from_millis(16));
        cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |s, cx| {
                if s.scene.generation != generation || s.scene.active != Some(index) {
                    return;
                }
                s.scene.timer_scheduled = false;
                if s.scene.pending.is_some() {
                    s.render_pending_cover(cx);
                    return;
                }
                let hovered = s.scene.hovered == Some(index);
                if !s.scene.current_pose.is_near(s.scene.target_pose) {
                    let now = Instant::now();
                    let dt = s
                        .scene
                        .last_step_at
                        .map_or(0.016, |at| now.duration_since(at).as_secs_f32());
                    s.scene.last_step_at = Some(now);
                    let next = s
                        .scene
                        .current_pose
                        .step_with_dt(s.scene.target_pose, dt, hovered);
                    s.scene.current_pose = next;
                    if s.scene.hovered.is_none() && next.is_at_rest() {
                        s.clear_cover();
                        cx.notify();
                    } else if let Some(art) = s.scene.active_art.clone() {
                        s.scene.pending =
                            Some((index, art, next, s.scene.active_appearance));
                        s.render_pending_cover(cx);
                    }
                } else if s.scene.hovered.is_none() {
                    s.clear_cover();
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

/// The accent of the theme, as the cover scene takes it.
pub(crate) fn accent(cx: &App) -> [f32; 3] {
    let accent = rgb(palette(cx).accent);
    [accent.r, accent.g, accent.b]
}

/// The scene texture includes transparent bleed for tilted corners and glow.
/// Keep its display geometry shared across library and details.
pub(crate) fn paint_cover_scene(window: &mut Window, rect: Bounds<Pixels>, image: Arc<RenderImage>) {
    let bleed_x = rect.size.width * peligames_scene::BLEED_MARGIN;
    let bleed_y = rect.size.height * peligames_scene::BLEED_MARGIN;
    let expanded = Bounds::new(
        point(rect.left()-bleed_x, rect.top()-bleed_y),
        size(rect.size.width+bleed_x*2., rect.size.height+bleed_y*2.),
    );
    let _ = window.paint_image(expanded, Corners::default(), image, 0, false);
}
