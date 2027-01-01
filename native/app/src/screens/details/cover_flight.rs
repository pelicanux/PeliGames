//! Floating cover flight animation matching original `useCoverFlight.tsx` and `modern.css`:
//! clicking a library cover dims/desaturates the card in-place (`is-away`) while a crisp
//! full-color copy flies above the dialog into `#details-cover`, then smoothly returns on close.
use super::*;
use crate::screens::library::{artwork, model};
use std::{cell::Cell, rc::Rc, time::Instant};

pub const FLIGHT_DURATION_SECS: f32 = 0.310;
pub const LANDING_HOLD_SECS: f32 = 0.016;
pub const LANDING_FADE_SECS: f32 = 0.100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlightPhase {
    Opening,
    Returning,
}

#[derive(Clone)]
pub struct CoverFlight {
    pub identity: String,
    pub game: LibraryGame,
    pub phase: FlightPhase,
    pub source_bounds: Bounds<Pixels>,
    pub source_radius: f32,
    pub target_radius: f32,
    pub started: Instant,
    pub landed_at: Option<Instant>,
    pub last_painted_bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl CoverFlight {
    pub fn start_opening(
        identity: String,
        game: LibraryGame,
        source_bounds: Bounds<Pixels>,
        source_radius: f32,
        target_radius: f32,
    ) -> Self {
        Self {
            identity,
            game,
            phase: FlightPhase::Opening,
            source_bounds,
            source_radius,
            target_radius,
            started: Instant::now(),
            landed_at: None,
            last_painted_bounds: Rc::new(Cell::new(source_bounds)),
        }
    }

    pub fn start_returning(
        identity: String,
        game: LibraryGame,
        source_bounds: Bounds<Pixels>,
        source_radius: f32,
        target_radius: f32,
    ) -> Self {
        Self {
            identity,
            game,
            phase: FlightPhase::Returning,
            source_bounds,
            source_radius,
            target_radius,
            started: Instant::now(),
            landed_at: None,
            last_painted_bounds: Rc::new(Cell::new(source_bounds)),
        }
    }

    /// Evaluate flight progress `[0.0, 1.0]` and post-landing crossfade opacity.
    pub fn sample_at(&self, now: Instant) -> (f32, f32) {
        let elapsed = now.saturating_duration_since(self.started).as_secs_f32();
        let raw_t = (elapsed / FLIGHT_DURATION_SECS).clamp(0.0, 1.0);
        let ease = cubic_bezier_ease(raw_t);
        let opacity = match self.landed_at {
            Some(landed) => {
                let since = now.saturating_duration_since(landed).as_secs_f32();
                let fade_t = ((since - LANDING_HOLD_SECS).max(0.0) / LANDING_FADE_SECS).min(1.0);
                1.0 - ease_out(fade_t)
            }
            None => 1.0,
        };
        (ease, opacity)
    }

    pub fn is_finished_at(&self, now: Instant) -> bool {
        self.landed_at.is_some_and(|landed| {
            now.saturating_duration_since(landed).as_secs_f32()
                >= LANDING_HOLD_SECS + LANDING_FADE_SECS
        })
    }
}

/// Evaluates CSS `cubic-bezier(0.25, 0.1, 0.25, 1.0)` (`ease`).
pub fn cubic_bezier_ease(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let sample_x = |t: f32| -> f32 {
        let inv = 1.0 - t;
        3.0 * inv * inv * t * 0.25 + 3.0 * inv * t * t * 0.25 + t * t * t
    };
    let sample_y = |t: f32| -> f32 {
        let inv = 1.0 - t;
        3.0 * inv * inv * t * 0.1 + 3.0 * inv * t * t * 1.0 + t * t * t
    };
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    let mut t = x;
    for _ in 0..12 {
        t = 0.5 * (lo + hi);
        if sample_x(t) < x {
            lo = t;
        } else {
            hi = t;
        }
    }
    sample_y(t).clamp(0.0, 1.0)
}

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

pub fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn lerp_bounds(from: Bounds<Pixels>, to: Bounds<Pixels>, t: f32) -> Bounds<Pixels> {
    let x = lerp_f32(f32::from(from.origin.x), f32::from(to.origin.x), t);
    let y = lerp_f32(f32::from(from.origin.y), f32::from(to.origin.y), t);
    let w = lerp_f32(f32::from(from.size.width), f32::from(to.size.width), t);
    let h = lerp_f32(f32::from(from.size.height), f32::from(to.size.height), t);
    Bounds {
        origin: point(px(x), px(y)),
        size: size(px(w.max(1.0)), px(h.max(1.0))),
    }
}

pub fn has_valid_bounds(bounds: Bounds<Pixels>) -> bool {
    f32::from(bounds.size.width) > 1.0 && f32::from(bounds.size.height) > 1.0
}

pub fn bounds_overlap(a: Bounds<Pixels>, b: Bounds<Pixels>) -> bool {
    if !has_valid_bounds(a) || !has_valid_bounds(b) {
        return false;
    }
    let ax1 = f32::from(a.origin.x);
    let ay1 = f32::from(a.origin.y);
    let ax2 = ax1 + f32::from(a.size.width);
    let ay2 = ay1 + f32::from(a.size.height);
    let bx1 = f32::from(b.origin.x);
    let by1 = f32::from(b.origin.y);
    let bx2 = bx1 + f32::from(b.size.width);
    let by2 = by1 + f32::from(b.size.height);
    ax1 < bx2 && ax2 > bx1 && ay1 < by2 && ay2 > by1
}

impl Shell {
    /// Advance flight landing/completion state once per frame before any views inspect
    /// `is_cover_away` or `is_details_cover_hidden`.
    pub(crate) fn advance_cover_flight(&mut self, window: &mut Window) {
        let Some(flight) = self.cover_flight.as_mut() else {
            return;
        };
        let now = Instant::now();
        if flight.is_finished_at(now) {
            self.cover_flight = None;
            return;
        }
        if flight.landed_at.is_none()
            && now.saturating_duration_since(flight.started).as_secs_f32() >= FLIGHT_DURATION_SECS
        {
            flight.landed_at = Some(now);
        }
        window.request_animation_frame();
    }

    pub(crate) fn begin_opening_cover_flight(&mut self, index: usize) {
        if cfg!(test) || self.preferences.reduce_motion {
            self.cover_flight = None;
            return;
        }
        let Some(game) = self.games.get(index).cloned() else {
            self.cover_flight = None;
            return;
        };
        let identity = model::identity(&game);
        let scale = self.preferences.scale;
        let card_radius = (16.0 * scale - 1.0).max(0.0);

        // If reversing mid-return of the same game, resume smoothly from its live painted rect.
        let source_bounds = self
            .cover_flight
            .as_ref()
            .filter(|f| f.identity == identity && f.landed_at.is_none())
            .map(|f| f.last_painted_bounds.get())
            .filter(|&b| has_valid_bounds(b))
            .or_else(|| {
                let candidate = self
                    .library_runtime
                    .portrait_bounds
                    .borrow()
                    .get(&identity)
                    .copied()?;
                let viewport = self.library_runtime.scroll_viewport.get();
                if has_valid_bounds(candidate)
                    && (!has_valid_bounds(viewport) || bounds_overlap(candidate, viewport))
                {
                    Some(candidate)
                } else {
                    None
                }
            });

        let Some(source_bounds) = source_bounds else {
            self.cover_flight = None;
            return;
        };
        self.cover_flight = Some(CoverFlight::start_opening(
            identity,
            game,
            source_bounds,
            card_radius,
            super::cover::details_cover_radius(super::header::FULL_COVER_WIDTH * scale),
        ));
    }

    pub(crate) fn begin_returning_cover_flight(&mut self) {
        if cfg!(test) || self.preferences.reduce_motion {
            self.cover_flight = None;
            return;
        }
        let Some(game) = self.details_runtime.selected.clone() else {
            return;
        };
        let identity = model::identity(&game);
        if !self.games.iter().any(|g| model::identity(g) == identity) {
            self.cover_flight = None;
            return;
        }
        let target_bounds = self
            .library_runtime
            .portrait_bounds
            .borrow()
            .get(&identity)
            .copied();
        let viewport = self.library_runtime.scroll_viewport.get();
        let Some(target_bounds) = target_bounds else {
            self.cover_flight = None;
            return;
        };
        if !has_valid_bounds(target_bounds)
            || (has_valid_bounds(viewport) && !bounds_overlap(target_bounds, viewport))
        {
            self.cover_flight = None;
            return;
        }
        let source_bounds = self
            .cover_flight
            .as_ref()
            .filter(|f| f.identity == identity && f.landed_at.is_none())
            .map(|f| f.last_painted_bounds.get())
            .filter(|&b| has_valid_bounds(b))
            .unwrap_or_else(|| self.details_runtime.anchor_cell("details-cover").get());
        if !has_valid_bounds(source_bounds) {
            self.cover_flight = None;
            return;
        }
        let scale = self.preferences.scale;
        let card_radius = (16.0 * scale - 1.0).max(0.0);
        self.cover_flight = Some(CoverFlight::start_returning(
            identity,
            game,
            source_bounds,
            super::cover::details_cover_radius(f32::from(source_bounds.size.width)),
            card_radius,
        ));
    }

    pub(crate) fn is_cover_away(&self, game: &LibraryGame) -> bool {
        let id = model::identity(game);
        if let Some(flight) = &self.cover_flight
            && flight.identity == id
        {
            return !(flight.phase == FlightPhase::Returning && flight.landed_at.is_some());
        }
        matches!(self.route, Route::Game(_))
            && self
                .details_runtime
                .selected
                .as_ref()
                .is_some_and(|selected| model::identity(selected) == id)
    }

    pub(crate) fn is_details_cover_hidden(&self, game: &LibraryGame) -> bool {
        let id = model::identity(game);
        self.cover_flight
            .as_ref()
            .is_some_and(|flight| flight.identity == id && flight.landed_at.is_none())
    }

    pub(crate) fn cover_flight_layer(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let flight = self.cover_flight.as_ref()?.clone();
        let now = Instant::now();
        let (ease, opacity) = flight.sample_at(now);
        if opacity <= 0.001 {
            return None;
        }
        let phase = flight.phase;
        let identity = flight.identity.clone();
        let source_bounds = flight.source_bounds;
        let source_radius = flight.source_radius;
        let target_radius = flight.target_radius;
        let landed = flight.landed_at.is_some();
        let last_painted = flight.last_painted_bounds.clone();
        let details_cover_cell = self.details_runtime.anchor_cell("details-cover");
        let portrait_bounds_map = self.library_runtime.portrait_bounds.clone();
        let image = artwork::cached_game_cover(&flight.game.info);
        let label = artwork::available(&flight.game.info.cover_url)
            .is_none()
            .then(|| flight.game.info.name.clone());
        let scale = self.preferences.scale;
        let shadow_alpha = match phase {
            FlightPhase::Opening => 1.0,
            FlightPhase::Returning => {
                if landed {
                    0.0
                } else {
                    let raw_t = (now.saturating_duration_since(flight.started).as_secs_f32()
                        / FLIGHT_DURATION_SECS)
                        .clamp(0.0, 1.0);
                    (1.0 - ease_out(raw_t)).clamp(0.0, 1.0)
                }
            }
        };

        Some(
            div()
                .id("cover-flight-layer")
                .absolute()
                .top(px(crate::screens::titlebar::height(cx)))
                .bottom_0()
                .left_0()
                .right_0()
                .overflow_hidden()
                .opacity(opacity)
                .child(
                    canvas(
                        |_, _, _| {},
                        move |_, _, window, cx| {
                            let target_bounds = match phase {
                                FlightPhase::Opening => details_cover_cell.get(),
                                FlightPhase::Returning => portrait_bounds_map
                                    .borrow()
                                    .get(&identity)
                                    .copied()
                                    .unwrap_or_default(),
                            };
                            let endpoint = if has_valid_bounds(target_bounds) {
                                target_bounds
                            } else {
                                let fallback = last_painted.get();
                                if has_valid_bounds(fallback) {
                                    fallback
                                } else {
                                    source_bounds
                                }
                            };
                            let rect = if landed {
                                endpoint
                            } else {
                                lerp_bounds(source_bounds, endpoint, ease)
                            };
                            last_painted.set(rect);
                            let radius = lerp_f32(source_radius, target_radius, ease);
                            let corners = Corners::all(px(radius));

                            if shadow_alpha > 0.01 {
                                window.paint_shadows(
                                    rect,
                                    corners,
                                    &[BoxShadow {
                                        color: Rgba {
                                            r: 0.0,
                                            g: 0.0,
                                            b: 0.0,
                                            a: 0.55 * shadow_alpha,
                                        }
                                        .into(),
                                        offset: point(px(0.), px(24.)),
                                        blur_radius: px(50.),
                                        spread_radius: px(0.),
                                    }],
                                );
                            }

                            if let Some(ref img) = image {
                                let _ = window.paint_image(rect, corners, img.clone(), 0, false);
                            } else {
                                window.paint_quad(
                                    fill(
                                        rect,
                                        linear_gradient(
                                            135.,
                                            linear_color_stop(rgb(0x1e3a8a), 0.),
                                            linear_color_stop(rgb(0x312e81), 1.),
                                        ),
                                    )
                                    .corner_radii(corners),
                                );
                            }
                            if let Some(name) = &label {
                                super::cover::paint_label(name, rect, scale, window, cx);
                            }

                            if shadow_alpha > 0.01 {
                                window.paint_quad(
                                    outline(
                                        rect,
                                        Rgba {
                                            r: 1.0,
                                            g: 1.0,
                                            b: 1.0,
                                            a: 0.12 * shadow_alpha,
                                        },
                                        BorderStyle::Solid,
                                    )
                                    .corner_radii(corners),
                                );
                            }
                        },
                    )
                    .size_full(),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{CoverFlight, cubic_bezier_ease, lerp_bounds};
    use gpui::{Bounds, point, px, size};
    use std::time::{Duration, Instant};

    #[test]
    fn cubic_bezier_ease_endpoints_and_monotonic() {
        assert_eq!(cubic_bezier_ease(0.0), 0.0);
        assert_eq!(cubic_bezier_ease(1.0), 1.0);
        let a = cubic_bezier_ease(0.2);
        let b = cubic_bezier_ease(0.5);
        let c = cubic_bezier_ease(0.8);
        assert!(a > 0.2 && a < b && b < c && c < 1.0);
    }

    #[test]
    fn lerp_bounds_interpolates_origin_and_size() {
        let from = Bounds {
            origin: point(px(100.), px(400.)),
            size: size(px(150.), px(225.)),
        };
        let to = Bounds {
            origin: point(px(200.), px(100.)),
            size: size(px(300.), px(450.)),
        };
        let mid = lerp_bounds(from, to, 0.5);
        assert_eq!(f32::from(mid.origin.x), 150.);
        assert_eq!(f32::from(mid.origin.y), 250.);
        assert_eq!(f32::from(mid.size.width), 225.);
        assert_eq!(f32::from(mid.size.height), 337.5);
    }

    #[test]
    fn landing_transition_sets_fade_after_hold_window() {
        let t0 = Instant::now();
        let mut flight = CoverFlight::start_opening(
            "PeliGames:/games/test".into(),
            peligames_desktop::library::LibraryGame::from_info(peligames_desktop::GameInfo {
                name: "Test".into(),
                path: "/games/test".into(),
                app_id: None,
                cover_url: None,
                launcher: "PeliGames".into(),
            }),
            Bounds::default(),
            15.,
            16.,
        );
        flight.started = t0;
        assert_eq!(flight.sample_at(t0).1, 1.0);
        assert!(!flight.is_finished_at(t0));

        let landed = t0 + Duration::from_millis(315);
        flight.landed_at = Some(landed);
        assert_eq!(flight.sample_at(landed).1, 1.0);
        assert!(!flight.is_finished_at(landed));

        let mid_fade = landed + Duration::from_millis(66);
        let (_, op) = flight.sample_at(mid_fade);
        assert!(op > 0.0 && op < 1.0);
        assert!(!flight.is_finished_at(mid_fade));

        let done = landed + Duration::from_millis(120);
        assert!(flight.is_finished_at(done));
    }
}
