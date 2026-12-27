//! Hold-to-launch cover feedback and full-screen launch teleport overlay matching original
//! `GameGrid.tsx`, `CoverLaunchTeleport.tsx`, `CoverFreeze.tsx`, `CoverHoldProgress.tsx`,
//! `CoverHoldParticles.tsx`, `CoverParticleTransport.tsx`, `CoverTuxRise.tsx`, `CoverTuxPeek.tsx`,
//! and `CoverWaterFill.tsx`.
use super::{artwork, model};
use crate::{
    screens::{
        Route,
        details::cover_flight::{
            cubic_bezier_ease, ease_out, has_valid_bounds, lerp_bounds, lerp_f32,
        },
    },
    state::Shell,
    widgets::{
        motion::{cubic_bezier, whole_pixel},
        palette,
        theme::mix_rgb,
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::{interface::LaunchEffect, library::LibraryGame};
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

pub struct LaunchTeleport {
    pub generation: u64,
    pub identity: String,
    pub game: LibraryGame,
    pub effect: LaunchEffect,
    pub source_bounds: Bounds<Pixels>,
    pub source_radius: f32,
    pub delay: Duration,
    pub started_at: Instant,
    pub landed_at: Option<Instant>,
    pub shard_colors: Vec<u32>,
    pub cancel_focus: FocusHandle,
    pub _task: Option<Task<()>>,
}

#[derive(Clone, Copy)]
struct ShardPiece {
    v: [(f32, f32); 3],
    cx: f32,
    cy: f32,
    scatter_x: f32,
    scatter_y: f32,
    rot_deg: f32,
    delay_t: f32,
}

#[derive(Clone, Copy)]
struct HoldParticle {
    left: f32,
    top: f32,
    size: f32,
    delay: f32,
    duration: f32,
    dx: f32,
    dy: f32,
}

#[derive(Clone, Copy)]
struct TransportTile {
    col: usize,
    row: usize,
    scatter_dx: f32,
    scatter_dy: f32,
    scatter_scale: f32,
    delay_t: f32,
}

fn rgba_with_alpha(hex: u32, alpha: f32) -> Rgba {
    let mut c = rgb(hex);
    c.a = alpha.clamp(0.0, 1.0);
    c
}

fn stroke_box(bounds: Bounds<Pixels>, color: Rgba, width: f32, radius: f32) -> PaintQuad {
    let mut quad = outline(bounds, color, BorderStyle::Solid);
    quad.border_widths = px(width).into();
    quad.corner_radii = Corners::all(px(radius));
    quad
}

fn cover_crack_segments() -> &'static [&'static [(f32, f32)]] {
    &[
        &[(50.0, 0.0), (47.0, 18.0), (52.0, 32.0), (48.0, 48.0)],
        &[(47.0, 18.0), (35.0, 24.0), (26.0, 30.0)],
        &[(52.0, 32.0), (63.0, 36.0), (72.0, 33.0)],
        &[(0.0, 64.0), (19.0, 58.0), (33.0, 53.0), (48.0, 48.0)],
        &[(19.0, 58.0), (24.0, 72.0), (21.0, 82.0)],
        &[(33.0, 53.0), (37.0, 40.0)],
        &[(100.0, 32.0), (80.0, 39.0), (66.0, 43.0), (48.0, 48.0)],
        &[(80.0, 39.0), (76.0, 24.0), (82.0, 15.0)],
        &[(66.0, 43.0), (70.0, 56.0), (77.0, 64.0)],
        &[(56.0, 100.0), (52.0, 80.0), (49.0, 65.0), (48.0, 48.0)],
        &[(52.0, 80.0), (65.0, 77.0), (74.0, 82.0)],
        &[(49.0, 65.0), (38.0, 73.0), (33.0, 85.0)],
        &[(14.0, 0.0), (23.0, 19.0), (35.0, 24.0)],
        &[(0.0, 28.0), (17.0, 33.0), (28.0, 39.0), (48.0, 48.0)],
        &[(94.0, 100.0), (82.0, 85.0), (70.0, 70.0), (48.0, 48.0)],
        &[(0.0, 90.0), (14.0, 82.0), (26.0, 72.0)],
        &[(100.0, 64.0), (86.0, 59.0), (74.0, 54.0)],
    ]
}

fn freeze_cracks() -> &'static [&'static [(f32, f32)]] {
    &[
        &[(50.0, 48.0), (42.0, 31.0), (37.0, 17.0), (39.0, 4.0)],
        &[(42.0, 31.0), (29.0, 26.0), (16.0, 28.0)],
        &[(50.0, 48.0), (61.0, 32.0), (73.0, 22.0), (88.0, 13.0)],
        &[(61.0, 32.0), (68.0, 41.0), (85.0, 44.0)],
        &[(50.0, 48.0), (32.0, 54.0), (18.0, 62.0), (5.0, 68.0)],
        &[(32.0, 54.0), (26.0, 72.0), (19.0, 88.0)],
        &[(50.0, 48.0), (64.0, 62.0), (76.0, 76.0), (92.0, 91.0)],
        &[(64.0, 62.0), (53.0, 78.0), (51.0, 95.0)],
        &[(50.0, 48.0), (55.0, 22.0), (60.0, 6.0)],
        &[(50.0, 48.0), (22.0, 44.0), (7.0, 40.0)],
        &[(50.0, 48.0), (78.0, 55.0), (95.0, 61.0)],
        &[(50.0, 48.0), (45.0, 70.0), (35.0, 86.0)],
        &[(16.0, 12.0), (25.0, 20.0), (35.0, 25.0)],
        &[(86.0, 72.0), (77.0, 66.0), (67.0, 62.0)],
    ]
}

fn freeze_glints() -> [(f32, f32, f32); 6] {
    [
        (23.0, 22.0, 0.72),
        (78.0, 27.0, 0.90),
        (30.0, 66.0, 0.82),
        (72.0, 74.0, 1.05),
        (52.0, 18.0, 0.96),
        (60.0, 52.0, 0.78),
    ]
}

fn shard_pieces() -> Vec<ShardPiece> {
    let cols = 3usize;
    let rows = 4usize;
    let mut out = Vec::with_capacity(cols * rows * 2);
    for row in 0..rows {
        for col in 0..cols {
            let x0 = col as f32 / cols as f32;
            let x1 = (col + 1) as f32 / cols as f32;
            let y0 = row as f32 / rows as f32;
            let y1 = (row + 1) as f32 / rows as f32;
            let tris = if (row + col) % 2 == 0 {
                [
                    [(x0, y0), (x1, y0), (x1, y1)],
                    [(x0, y0), (x1, y1), (x0, y1)],
                ]
            } else {
                [
                    [(x0, y0), (x1, y0), (x0, y1)],
                    [(x1, y0), (x1, y1), (x0, y1)],
                ]
            };
            for (tri_idx, v) in tris.into_iter().enumerate() {
                let idx = (row * cols + col) * 2 + tri_idx;
                let cx = (v[0].0 + v[1].0 + v[2].0) / 3.0;
                let cy = (v[0].1 + v[1].1 + v[2].1) / 3.0;
                let angle = (idx as f32 * 2.399_963_2) + 0.4;
                let radius = 65.0 + ((idx * 37) % 75) as f32;
                let dir_x = cx - 0.5;
                let dir_y = cy - 0.5;
                let scatter_x = dir_x * 160.0 + angle.cos() * radius;
                let scatter_y = dir_y * 190.0 + angle.sin() * radius - 22.0;
                let rot_deg = ((idx % 2) as f32 * 2.0 - 1.0) * (110.0 + ((idx * 53) % 140) as f32);
                let delay_t = (idx as f32 / 24.0) * 0.14;
                out.push(ShardPiece {
                    v,
                    cx,
                    cy,
                    scatter_x,
                    scatter_y,
                    rot_deg,
                    delay_t,
                });
            }
        }
    }
    out
}

fn hold_particles() -> Vec<HoldParticle> {
    // 32 deterministic spark particles matching CoverHoldParticles.tsx.
    (0..32)
        .map(|i| {
            let side = i % 4;
            let t = ((i * 29 + 11) % 100) as f32 / 100.0;
            let (left, top, dx, dy) = match side {
                0 => (t, 0.02, (t - 0.5) * 42.0, -34.0 - ((i * 13) % 28) as f32),
                1 => (
                    0.98,
                    t,
                    34.0 + ((i * 17) % 28) as f32,
                    (t - 0.5) * 38.0 - 14.0,
                ),
                2 => (t, 0.98, (t - 0.5) * 42.0, 32.0 + ((i * 11) % 26) as f32),
                _ => (
                    0.02,
                    t,
                    -34.0 - ((i * 19) % 28) as f32,
                    (t - 0.5) * 38.0 - 14.0,
                ),
            };
            HoldParticle {
                left,
                top,
                size: 5.0 + ((i * 7) % 6) as f32,
                delay: (i as f32 / 32.0) * 0.45,
                duration: 0.72 + ((i * 5) % 4) as f32 * 0.05,
                dx,
                dy,
            }
        })
        .collect()
}

fn transport_tiles() -> Vec<TransportTile> {
    let cols = 4usize;
    let rows = 6usize;
    let mut out = Vec::with_capacity(cols * rows);
    for row in 0..rows {
        for col in 0..cols {
            let idx = row * cols + col;
            let nx = (col as f32 + 0.5) / cols as f32 - 0.5;
            let ny = (row as f32 + 0.5) / rows as f32 - 0.5;
            let angle = idx as f32 * 1.91;
            out.push(TransportTile {
                col,
                row,
                scatter_dx: nx * 165.0 + angle.cos() * 48.0,
                scatter_dy: ny * 210.0 + angle.sin() * 48.0 - 20.0,
                scatter_scale: 0.72 + ((idx * 17) % 30) as f32 * 0.012,
                delay_t: (idx as f32 / 24.0) * 0.16,
            });
        }
    }
    out
}

/// Samples the average cover RGB for each of the 24 mosaic triangles (stored BGRA inside RenderImage).
pub fn sample_cover_shards(image: Option<&RenderImage>) -> Vec<u32> {
    let pieces = shard_pieces();
    let Some(img) = image else {
        return pieces
            .iter()
            .map(|p| mix_rgb(0x1e3a8a, 0x312e81, (p.cx + p.cy) * 0.5))
            .collect();
    };
    let size = img.size(0);
    let w = size.width.0.max(1) as usize;
    let h = size.height.0.max(1) as usize;
    let Some(bytes) = img.as_bytes(0) else {
        return pieces.iter().map(|_| 0x2a3d78).collect();
    };
    pieces
        .iter()
        .map(|p| {
            let mut r_sum = 0u64;
            let mut g_sum = 0u64;
            let mut b_sum = 0u64;
            let mut count = 0u64;
            // Sample 4 interior barycentric points per triangle for fast accurate color.
            for (u, v, w_bary) in [
                (0.33, 0.33, 0.34),
                (0.60, 0.20, 0.20),
                (0.20, 0.60, 0.20),
                (0.20, 0.20, 0.60),
            ] {
                let fx = (p.v[0].0 * u + p.v[1].0 * v + p.v[2].0 * w_bary).clamp(0.0, 0.999);
                let fy = (p.v[0].1 * u + p.v[1].1 * v + p.v[2].1 * w_bary).clamp(0.0, 0.999);
                let px_x = (fx * w as f32) as usize;
                let px_y = (fy * h as f32) as usize;
                let off = (px_y * w + px_x) * 4;
                if off + 2 < bytes.len() {
                    b_sum += bytes[off] as u64;
                    g_sum += bytes[off + 1] as u64;
                    r_sum += bytes[off + 2] as u64;
                    count += 1;
                }
            }
            if count == 0 {
                0x2a3d78
            } else {
                let r = (r_sum / count) as u32;
                let g = (g_sum / count) as u32;
                let b = (b_sum / count) as u32;
                (r << 16) | (g << 8) | b
            }
        })
        .collect()
}

fn paint_polylines(
    window: &mut Window,
    rect: Bounds<Pixels>,
    paths: &[&[(f32, f32)]],
    limit_count: usize,
    progress_each: impl Fn(usize) -> f32,
    width: f32,
    color: Rgba,
) {
    let x0 = f32::from(rect.origin.x);
    let y0 = f32::from(rect.origin.y);
    let w = f32::from(rect.size.width);
    let h = f32::from(rect.size.height);
    for (idx, pts) in paths.iter().take(limit_count).enumerate() {
        let prog = progress_each(idx).clamp(0.0, 1.0);
        if prog <= 0.01 || pts.len() < 2 {
            continue;
        }
        let mut total_len = 0.0f32;
        for seg in pts.windows(2) {
            let dx = (seg[1].0 - seg[0].0) * w / 100.0;
            let dy = (seg[1].1 - seg[0].1) * h / 100.0;
            total_len += (dx * dx + dy * dy).sqrt();
        }
        if total_len <= 0.01 {
            continue;
        }
        let target_len = total_len * prog;
        let mut walked = 0.0f32;
        let mut builder = PathBuilder::stroke(px(width));
        builder.move_to(point(
            px(x0 + pts[0].0 * w / 100.0),
            px(y0 + pts[0].1 * h / 100.0),
        ));
        for seg in pts.windows(2) {
            let p0 = (x0 + seg[0].0 * w / 100.0, y0 + seg[0].1 * h / 100.0);
            let p1 = (x0 + seg[1].0 * w / 100.0, y0 + seg[1].1 * h / 100.0);
            let seg_len = ((p1.0 - p0.0).powi(2) + (p1.1 - p0.1).powi(2)).sqrt();
            if walked + seg_len <= target_len {
                builder.line_to(point(px(p1.0), px(p1.1)));
                walked += seg_len;
            } else {
                let frac = ((target_len - walked) / seg_len.max(0.001)).clamp(0.0, 1.0);
                builder.line_to(point(
                    px(lerp_f32(p0.0, p1.0, frac)),
                    px(lerp_f32(p0.1, p1.1, frac)),
                ));
                break;
            }
        }
        if let Ok(path) = builder.build() {
            window.paint_path(path, color);
        }
    }
}

fn paint_progress_perimeter(
    window: &mut Window,
    rect: Bounds<Pixels>,
    radius: f32,
    accent: u32,
    progress: f32,
) {
    let x = f32::from(rect.origin.x);
    let y = f32::from(rect.origin.y);
    let w = f32::from(rect.size.width);
    let h = f32::from(rect.size.height);
    if w <= 4.0 || h <= 4.0 {
        return;
    }
    let inset = 1.2_f32;
    let ix = x + inset;
    let iy = y + inset;
    let iw = (w - 2.0 * inset).max(1.0);
    let ih = (h - 2.0 * inset).max(1.0);
    let r = (radius - inset).clamp(0.0, (iw * 0.45).min(ih * 0.45));
    let straight_w = (iw - 2.0 * r).max(0.0);
    let straight_h = (ih - 2.0 * r).max(0.0);
    let arc = std::f32::consts::FRAC_PI_2 * r;
    let total = (straight_w + straight_h) * 2.0 + 4.0 * arc;
    if total <= 1.0 {
        return;
    }
    let samples = 64usize;
    let perimeter_pt = |t: f32| -> Point<Pixels> {
        let mut d = (t.clamp(0.0, 1.0) * total).clamp(0.0, total);
        if d <= straight_w * 0.5 {
            return point(px(ix + iw * 0.5 + d), px(iy));
        }
        d -= straight_w * 0.5;
        if d <= arc {
            let a =
                -std::f32::consts::FRAC_PI_2 + (d / arc.max(0.001)) * std::f32::consts::FRAC_PI_2;
            return point(px(ix + iw - r + a.cos() * r), px(iy + r + a.sin() * r));
        }
        d -= arc;
        if d <= straight_h {
            return point(px(ix + iw), px(iy + r + d));
        }
        d -= straight_h;
        if d <= arc {
            let a = (d / arc.max(0.001)) * std::f32::consts::FRAC_PI_2;
            return point(px(ix + iw - r + a.cos() * r), px(iy + ih - r + a.sin() * r));
        }
        d -= arc;
        if d <= straight_w {
            return point(px(ix + iw - r - d), px(iy + ih));
        }
        d -= straight_w;
        if d <= arc {
            let a =
                std::f32::consts::FRAC_PI_2 + (d / arc.max(0.001)) * std::f32::consts::FRAC_PI_2;
            return point(px(ix + r + a.cos() * r), px(iy + ih - r + a.sin() * r));
        }
        d -= arc;
        if d <= straight_h {
            return point(px(ix), px(iy + ih - r - d));
        }
        d -= straight_h;
        if d <= arc {
            let a = std::f32::consts::PI + (d / arc.max(0.001)) * std::f32::consts::FRAC_PI_2;
            return point(px(ix + r + a.cos() * r), px(iy + r + a.sin() * r));
        }
        d -= arc;
        point(px(ix + r + d), px(iy))
    };

    // Subtle track directly on the cover border
    let mut track = PathBuilder::stroke(px(2.0));
    for i in 0..=samples {
        let pt = perimeter_pt(i as f32 / samples as f32);
        if i == 0 {
            track.move_to(pt);
        } else {
            track.line_to(pt);
        }
    }
    if let Ok(path) = track.build() {
        window.paint_path(path, rgba_with_alpha(accent, 0.22));
    }

    let p = cubic_bezier_ease(progress.clamp(0.0, 1.0));
    if p <= 0.01 {
        return;
    }
    let steps = ((samples as f32 * p).ceil() as usize).max(2);
    for (stroke_w, col) in [
        (5.0, rgba_with_alpha(accent, 0.24 * p.min(1.0))),
        (2.4, rgba_with_alpha(mix_rgb(accent, 0xffffff, 0.3), 0.96)),
    ] {
        let mut ring = PathBuilder::stroke(px(stroke_w));
        for i in 0..=steps {
            let pt = perimeter_pt((i as f32 / steps as f32) * p);
            if i == 0 {
                ring.move_to(pt);
            } else {
                ring.line_to(pt);
            }
        }
        if let Ok(path) = ring.build() {
            window.paint_path(path, col);
        }
    }
}

fn paint_freeze_overlay(
    window: &mut Window,
    rect: Bounds<Pixels>,
    radius: f32,
    hold_progress: f32,
    melt_elapsed: Option<f32>,
    elapsed_secs: f32,
) {
    let x = f32::from(rect.origin.x);
    let y = f32::from(rect.origin.y);
    let w = f32::from(rect.size.width);
    let h = f32::from(rect.size.height);
    let corners = Corners::all(px(radius));

    let melt_t = melt_elapsed
        .map(|m| ((m - 0.1) / 2.0).clamp(0.0, 1.0))
        .unwrap_or(0.0);
    let fade_out = melt_elapsed
        .map(|m| {
            if m > 1.55 {
                1.0 - ((m - 1.55) / 0.7).clamp(0.0, 1.0)
            } else {
                1.0
            }
        })
        .unwrap_or(1.0);
    let hold_visible = ((hold_progress - 0.09) / 0.09).clamp(0.0, 1.0);
    let alpha = hold_visible * fade_out;
    if alpha <= 0.01 {
        return;
    }

    // Ice coverage scales inward from edges during hold (0.1 -> 1.0), and melts from center during melt phase.
    let frost_in = ((hold_progress - 0.1) / 0.9).clamp(0.0, 1.0);
    let cover_strength = frost_in * (1.0 - melt_t);
    window.with_content_mask(Some(ContentMask { bounds: rect }), |window| {
        if cover_strength > 0.01 {
            // Icy translucent shell
            window.paint_quad(
                fill(
                    rect,
                    linear_gradient(
                        135.0,
                        linear_color_stop(
                            rgba_with_alpha(0xe8fdff, 0.36 * cover_strength * alpha),
                            0.0,
                        ),
                        linear_color_stop(
                            rgba_with_alpha(0x52c4eb, 0.42 * cover_strength * alpha),
                            1.0,
                        ),
                    ),
                )
                .corner_radii(corners),
            );
            // Facet polygons inside frozen layer
            for (poly, facet_col, facet_a) in [
                (
                    &[(0.0, 0.0), (58.0, 0.0), (26.0, 40.0), (0.0, 30.0)][..],
                    0xffffff,
                    0.16,
                ),
                (
                    &[(58.0, 0.0), (100.0, 0.0), (100.0, 38.0), (50.0, 26.0)][..],
                    0xdbfaff,
                    0.14,
                ),
                (
                    &[(0.0, 58.0), (34.0, 44.0), (50.0, 100.0), (0.0, 100.0)][..],
                    0xaef1ff,
                    0.18,
                ),
                (
                    &[(50.0, 100.0), (66.0, 56.0), (100.0, 44.0), (100.0, 100.0)][..],
                    0x73d7f8,
                    0.22,
                ),
            ] {
                let mut fb = PathBuilder::fill();
                for (i, &(px_pct, py_pct)) in poly.iter().enumerate() {
                    let pt = point(px(x + px_pct * w / 100.0), px(y + py_pct * h / 100.0));
                    if i == 0 {
                        fb.move_to(pt);
                    } else {
                        fb.line_to(pt);
                    }
                }
                if let Ok(path) = fb.build() {
                    window.paint_path(
                        path,
                        rgba_with_alpha(facet_col, facet_a * cover_strength * alpha),
                    );
                }
            }
            // Diagonal ice sheen band
            let mut sheen = PathBuilder::fill();
            sheen.move_to(point(px(x + w * 0.14), px(y)));
            sheen.line_to(point(px(x + w * 0.34), px(y)));
            sheen.line_to(point(px(x + w * 0.10), px(y + h * 0.34)));
            sheen.line_to(point(px(x), px(y + h * 0.22)));
            if let Ok(path) = sheen.build() {
                window.paint_path(
                    path,
                    rgba_with_alpha(0xffffff, 0.26 * cover_strength * alpha),
                );
            }
            // Thawing center circle hint during melt phase
            if melt_t > 0.02 && melt_t < 0.98 {
                let thaw_r = (w.hypot(h) * 0.55) * melt_t;
                let ring_bounds = Bounds {
                    origin: point(px(x + w * 0.5 - thaw_r), px(y + h * 0.5 - thaw_r)),
                    size: size(px(thaw_r * 2.0), px(thaw_r * 2.0)),
                };
                window.paint_quad(stroke_box(
                    ring_bounds,
                    rgba_with_alpha(0xe4fcff, 0.55 * (1.0 - melt_t)),
                    3.0,
                    thaw_r,
                ));
            }
        }

        // Ice glow frame border
        window.paint_quad(stroke_box(
            rect,
            rgba_with_alpha(0xd9fbff, 0.82 * frost_in * alpha * (1.0 - melt_t * 0.85)),
            2.0,
            radius,
        ));

        // Crystal cracks
        let crack_alpha = (1.0 - melt_t) * alpha;
        if crack_alpha > 0.02 {
            let crack_fn = |idx: usize| -> f32 {
                if melt_elapsed.is_some() {
                    1.0
                } else {
                    let start = (0.66 + idx as f32 * 0.015) / 1.2;
                    ((hold_progress - start) / 0.25).clamp(0.0, 1.0)
                }
            };
            paint_polylines(
                window,
                rect,
                freeze_cracks(),
                14,
                crack_fn,
                2.0,
                rgba_with_alpha(0x377a99, 0.72 * crack_alpha),
            );
            paint_polylines(
                window,
                rect,
                freeze_cracks(),
                14,
                crack_fn,
                0.85,
                rgba_with_alpha(0xf0fdff, 0.92 * crack_alpha),
            );
        }

        // Sparkle glints
        let glint_alpha = (1.0 - (melt_elapsed.unwrap_or(0.0) / 1.2).clamp(0.0, 1.0)) * alpha;
        if glint_alpha > 0.02 {
            for (gx, gy, delay_s) in freeze_glints() {
                let active_t = (hold_progress * 1.2 - delay_s).max(0.0);
                if active_t <= 0.0 && melt_elapsed.is_none() {
                    continue;
                }
                let phase = ((elapsed_secs - delay_s).rem_euclid(1.6)) / 1.6;
                let strength = if phase < 0.45 {
                    phase / 0.45
                } else {
                    (1.0 - phase) / 0.55
                }
                .clamp(0.0, 1.0);
                let s = (0.3 + 0.7 * strength) * (w * 0.036);
                let cx = x + gx * w / 100.0;
                let cy = y + gy * h / 100.0;
                let mut star = PathBuilder::fill();
                star.move_to(point(px(cx), px(cy - s)));
                star.line_to(point(px(cx + s * 0.22), px(cy - s * 0.22)));
                star.line_to(point(px(cx + s), px(cy)));
                star.line_to(point(px(cx + s * 0.22), px(cy + s * 0.22)));
                star.line_to(point(px(cx), px(cy + s)));
                star.line_to(point(px(cx - s * 0.22), px(cy + s * 0.22)));
                star.line_to(point(px(cx - s), px(cy)));
                star.line_to(point(px(cx - s * 0.22), px(cy - s * 0.22)));
                if let Ok(path) = star.build() {
                    window.paint_path(path, rgba_with_alpha(0xffffff, strength * glint_alpha));
                }
            }
        }

        // Melt water drops
        if let Some(m) = melt_elapsed {
            for (idx, drop_x) in [20.0_f32, 43.0, 67.0, 86.0].into_iter().enumerate() {
                let d_t = ((m - (0.45 + idx as f32 * 0.055)) / 0.55).clamp(0.0, 1.0);
                if d_t > 0.0 && d_t < 1.0 {
                    let drop_alpha = if d_t < 0.25 {
                        d_t / 0.25 * 0.8
                    } else {
                        (1.0 - (d_t - 0.25) / 0.75) * 0.8
                    };
                    let dx = x + drop_x * w / 100.0;
                    let dy = y + h * 0.72 + d_t * (h * 0.16);
                    let r = w * 0.025;
                    window.paint_quad(
                        fill(
                            Bounds {
                                origin: point(px(dx - r), px(dy - r * 1.4)),
                                size: size(px(r * 2.0), px(r * 2.8)),
                            },
                            rgba_with_alpha(0xc6f3ff, drop_alpha),
                        )
                        .corner_radii(Corners::all(px(r))),
                    );
                }
            }
        }
    });
}

fn paint_water_fill(
    window: &mut Window,
    rect: Bounds<Pixels>,
    radius: f32,
    fill_progress: f32,
    elapsed_secs: f32,
    reduced_motion: bool,
) {
    let p = fill_progress.clamp(0.0, 1.0);
    if p <= 0.01 {
        return;
    }
    let x = f32::from(rect.origin.x);
    let y = f32::from(rect.origin.y);
    let w = f32::from(rect.size.width);
    let h = f32::from(rect.size.height);
    let level_y = y + h * (1.05 - 1.05 * p);
    let wave_amp = if reduced_motion { 1.5 } else { 5.5 };
    let wave_phase = if reduced_motion {
        0.0
    } else {
        elapsed_secs * 9.5
    };

    window.with_content_mask(Some(ContentMask { bounds: rect }), |window| {
        // Water body up to surface level
        let mut wave = PathBuilder::fill();
        let steps = 28usize;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let px_x = x + t * w;
            let py_y = (level_y + (t * std::f32::consts::TAU * 2.0 + wave_phase).sin() * wave_amp)
                .clamp(y - 2.0, y + h);
            let pt = point(px(px_x), px(py_y));
            if i == 0 {
                wave.move_to(pt);
            } else {
                wave.line_to(pt);
            }
        }
        wave.line_to(point(px(x + w), px(y + h)));
        wave.line_to(point(px(x), px(y + h)));
        if let Ok(path) = wave.build() {
            window.paint_path(
                path,
                linear_gradient(
                    180.0,
                    linear_color_stop(rgba_with_alpha(0x4ccdff, 0.48), 0.0),
                    linear_color_stop(rgba_with_alpha(0x1376da, 0.72), 1.0),
                ),
            );
        }

        // Meniscus highlight ribbon
        let mut crest = PathBuilder::stroke(px(2.0));
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let px_x = x + t * w;
            let py_y = (level_y + (t * std::f32::consts::TAU * 2.0 + wave_phase).sin() * wave_amp)
                .clamp(y, y + h);
            let pt = point(px(px_x), px(py_y));
            if i == 0 {
                crest.move_to(pt);
            } else {
                crest.line_to(pt);
            }
        }
        if let Ok(path) = crest.build() {
            window.paint_path(path, rgba_with_alpha(0xbef1ff, 0.85));
        }

        // Shimmering diagonal light ripples & bubbles
        if !reduced_motion {
            for (bx_pct, radius_px, delay) in
                [(0.22, 3.0_f32, 0.0_f32), (0.64, 4.5, 0.2), (0.80, 3.0, 0.4)]
            {
                let bt = ((elapsed_secs - delay).rem_euclid(0.8)) / 0.8;
                let by = y + h * 0.92 - bt * 58.0;
                if by > level_y + 4.0 && by < y + h {
                    let b_alpha = if bt < 0.3 {
                        bt / 0.3
                    } else {
                        1.0 - (bt - 0.3) / 0.7
                    } * 0.75;
                    let bx = x + w * bx_pct + (bt * 8.0).sin() * 2.5;
                    let b_rect = Bounds {
                        origin: point(px(bx - radius_px), px(by - radius_px)),
                        size: size(px(radius_px * 2.0), px(radius_px * 2.0)),
                    };
                    window.paint_quad(stroke_box(
                        b_rect,
                        rgba_with_alpha(0xdcfaff, b_alpha),
                        1.2,
                        radius_px,
                    ));
                }
            }
        }
        window.paint_quad(stroke_box(
            rect,
            rgba_with_alpha(0x74d4ff, 0.55 * p),
            1.5,
            radius,
        ));
    });
}

/// Paints Tux's descending right eyelid and closed-eye curved lash matching `CoverTuxPeek.tsx`
/// in `viewBox="7 0 10 9"`, rotated around `tux_bounds.center()` by `angle_deg`.
fn paint_tux_wink_eyelid(
    window: &mut Window,
    tux_bounds: Bounds<Pixels>,
    angle_deg: f32,
    lid_scale: f32,
    lash_alpha: f32,
) {
    if lid_scale <= 0.01 && lash_alpha <= 0.01 {
        return;
    }
    let center = tux_bounds.center();
    let cx = f32::from(center.x);
    let cy = f32::from(center.y);
    let tw = f32::from(tux_bounds.size.width);
    let th = f32::from(tux_bounds.size.height);
    let (sin_a, cos_a) = angle_deg.to_radians().sin_cos();
    let map_pt = |vx: f32, vy: f32| -> Point<Pixels> {
        let lx = ((vx - 7.0) / 10.0 - 0.5) * tw;
        let ly = (vy / 9.0 - 0.5) * th;
        point(
            px(cx + lx * cos_a - ly * sin_a),
            px(cy + lx * sin_a + ly * cos_a),
        )
    };

    if lid_scale > 0.01 {
        let ry = 1.5 * lid_scale.clamp(0.0, 1.0);
        let mut lid = PathBuilder::fill();
        for i in 0..=20 {
            let a = (i as f32 / 20.0) * std::f32::consts::TAU;
            let pt = map_pt(13.04 + a.cos() * 1.46, 3.20 + ry * (1.0 + a.sin()));
            if i == 0 {
                lid.move_to(pt);
            } else {
                lid.line_to(pt);
            }
        }
        if let Ok(path) = lid.build() {
            window.paint_path(path, rgb(0x141820));
        }
    }

    if lash_alpha > 0.01 {
        let mut lash = PathBuilder::stroke(px((0.24 / 10.0 * tw).max(1.2)));
        lash.move_to(map_pt(12.02, 4.86));
        lash.curve_to(map_pt(14.06, 4.86), map_pt(13.04, 5.50));
        if let Ok(path) = lash.build() {
            window.paint_path(path, rgba_with_alpha(0xfafaf5, lash_alpha));
        }
    }
}

fn tux_svg_layer(
    asset_name: &'static str,
    color: u32,
    angle_rad: f32,
    shift: Point<Pixels>,
) -> Svg {
    svg()
        .path(SharedString::from(asset_name))
        .absolute()
        .inset_0()
        .size_full()
        .text_color(rgb(color))
        .with_transformation(Transformation::rotate(radians(angle_rad)).with_translation(shift))
}

/// Builds the peeking Tux head (`viewBox="7 0 10 9"`) positioned at the cover's bottom-right corner.
/// `shift` moves it by the fraction of a device pixel that layout cannot express.
fn tux_peek_element(
    cover_w: f32,
    cover_h: f32,
    shown: f32,
    lid_scale: f32,
    lash_alpha: f32,
    shift: Point<Pixels>,
) -> Div {
    let tux_w = cover_w * 0.86;
    let tux_h = tux_w * 0.9;
    let hidden = 1.0 - shown.clamp(0.0, 1.0);
    let tux_x = cover_w * 1.10 - tux_w + hidden * 0.85 * tux_w;
    let tux_y = cover_h * 1.03 - tux_h + hidden * 0.80 * tux_h;
    let angle_deg = lerp_f32(-6.0, 12.0, hidden);
    let angle_rad = angle_deg.to_radians();

    div()
        .debug_selector(|| "tux-peek-head".into())
        .absolute()
        .left(px(tux_x))
        .top(px(tux_y))
        .w(px(tux_w))
        .h(px(tux_h))
        .child(
            tux_svg_layer("tux-head-white.svg", 0xfafaf5, angle_rad, shift)
                .debug_selector(|| "tux-layer-white".into()),
        )
        .child(
            tux_svg_layer("tux-head-dark.svg", 0x141820, angle_rad, shift)
                .debug_selector(|| "tux-layer-dark".into()),
        )
        .when(lid_scale > 0.01 || lash_alpha > 0.01, |d| {
            d.child(
                canvas(
                    |_, _, _| {},
                    move |b, _, window, _| {
                        paint_tux_wink_eyelid(window, b + shift, angle_deg, lid_scale, lash_alpha);
                    },
                )
                .absolute()
                .inset_0(),
            )
        })
        .child(
            tux_svg_layer("tux-head-beak.svg", 0xffc02b, angle_rad, shift)
                .debug_selector(|| "tux-layer-beak".into()),
        )
        .child(
            tux_svg_layer("tux-head-beak-outline.svg", 0x8e4d0d, angle_rad, shift)
                .debug_selector(|| "tux-layer-beak-outline".into()),
        )
}

fn paint_cover_aura(
    window: &mut Window,
    center: Point<Pixels>,
    max_r: f32,
    accent: u32,
    alpha: f32,
) {
    if alpha <= 0.01 || max_r <= 1.0 {
        return;
    }
    let cx = f32::from(center.x);
    let cy = f32::from(center.y);
    // Concentric SDF quads avoid texture-atlas edge sampling artifacts (bilinear bleed)
    // and Gaussian blur shader overhead.
    const STEPS: usize = 12;
    for i in 0..STEPS {
        let t = i as f32 / (STEPS - 1) as f32;
        let r = max_r * lerp_f32(1.0, 0.28, t);
        let step_alpha = lerp_f32(0.013, 0.024, t) * alpha;
        if step_alpha <= 0.001 {
            continue;
        }
        window.paint_quad(
            fill(
                Bounds {
                    origin: point(px(cx - r), px(cy - r)),
                    size: size(px(r * 2.0), px(r * 2.0)),
                },
                rgba_with_alpha(accent, step_alpha),
            )
            .corner_radii(px(r)),
        );
    }
}

fn paint_rotating_rays(
    window: &mut Window,
    center: Point<Pixels>,
    radius: f32,
    accent: u32,
    alpha: f32,
    angle_offset: f32,
) {
    if alpha <= 0.01 {
        return;
    }
    let cx = f32::from(center.x);
    let cy = f32::from(center.y);
    const RAY_COUNT: usize = 14;
    let inner_start = radius * 0.22;
    let half_w = (4.8_f32 / 2.0).to_radians();

    let mut ray_trig = [((0.0_f32, 0.0_f32), (0.0_f32, 0.0_f32)); RAY_COUNT];
    for (i, slot) in ray_trig.iter_mut().enumerate() {
        let base_a = (i as f32 / RAY_COUNT as f32) * std::f32::consts::TAU + angle_offset;
        let (ls, lc) = (base_a - half_w).sin_cos();
        let (rs, rc) = (base_a + half_w).sin_cos();
        *slot = ((lc, ls), (rc, rs));
    }

    for (t0, t1, weight) in [(0.0_f32, 0.48_f32, 0.068_f32), (0.48, 1.00, 0.026)] {
        let r0 = lerp_f32(inner_start, radius, t0);
        let r1 = lerp_f32(inner_start, radius, t1);
        let band_alpha = weight * alpha;
        if band_alpha <= 0.002 {
            continue;
        }
        let mut batch = PathBuilder::fill();
        for &((lc, ls), (rc, rs)) in &ray_trig {
            batch.move_to(point(px(cx + lc * r0), px(cy + ls * r0)));
            batch.line_to(point(px(cx + lc * r1), px(cy + ls * r1)));
            batch.line_to(point(px(cx + rc * r1), px(cy + rs * r1)));
            batch.line_to(point(px(cx + rc * r0), px(cy + rs * r0)));
            batch.close();
        }
        if let Ok(path) = batch.build() {
            window.paint_path(path, rgba_with_alpha(accent, band_alpha));
        }
    }
}

fn paint_cover_launch_shadow(
    window: &mut Window,
    rect: Bounds<Pixels>,
    radius: f32,
    _accent: u32,
    strength: f32,
) {
    let s = strength.clamp(0.0, 1.0);
    if s <= 0.01 {
        return;
    }
    window.paint_shadows(
        rect,
        Corners::all(px(radius)),
        &[BoxShadow {
            color: rgba_with_alpha(0x000000, 0.52 * s).into(),
            offset: point(px(0.), px(20. * s)),
            blur_radius: px(28.),
            spread_radius: px(0.),
        }],
    );
}

fn ease_in_out_sheen(t: f32) -> f32 {
    // Smooth approximation of CSS cubic-bezier(0.4, 0.0, 0.2, 1.0).
    let x = t.clamp(0.0, 1.0);
    if x < 0.5 {
        2.0 * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(2) * 0.5
    }
}

/// `cover-launch-float`: 6px up and back in 3.2s, `ease-in-out` each way.
fn cover_float(landed_secs: f32) -> f32 {
    let phase = (landed_secs / 3.2).fract() * 2.0;
    let rise = if phase < 1.0 { phase } else { 2.0 - phase };
    -6.0 * cubic_bezier(0.42, 0.0, 0.58, 1.0, rise)
}

/// Where the artwork of a cover at `rect` is painted: half a device pixel past every side, for its
/// edge to be antialiased.
fn artwork_plane(rect: Bounds<Pixels>, device: f32) -> Bounds<Pixels> {
    rect.dilate(px(0.5 / device))
}

/// The cover glides with its shadow and border, so it is not moved to whole pixels.
fn paint_cover_artwork(
    window: &mut Window,
    rect: Bounds<Pixels>,
    radius: f32,
    image: Option<&Arc<RenderImage>>,
    opacity: f32,
) {
    if opacity <= 0.01 {
        return;
    }
    let corners = Corners::all(px(radius));
    if let Some(img) = image {
        let plane = artwork_plane(rect, window.scale_factor());
        let _ = window.paint_image_unsnapped(plane, rect, corners, img.clone(), 0, false);
    } else {
        window.paint_quad(
            fill(
                rect,
                linear_gradient(
                    135.0,
                    linear_color_stop(rgba_with_alpha(0x1e3a8a, opacity), 0.0),
                    linear_color_stop(rgba_with_alpha(0x312e81, opacity), 1.0),
                ),
            )
            .corner_radii(corners),
        );
    }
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
        self.suppress_hold_click = None;
        if self.route != Route::Library
            || self.launch_teleport.is_some()
            || self.installation_busy
            || self.library_mutation_busy()
        {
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
        let source_bounds = self
            .library_runtime
            .portrait_bounds
            .borrow()
            .get(&identity)
            .copied()
            .filter(|&b| has_valid_bounds(b))
            .unwrap_or(Bounds {
                origin: point(
                    px(f32::from(start_pos.x) - 80.0),
                    px(f32::from(start_pos.y) - 120.0),
                ),
                size: size(px(160.0), px(240.0)),
            });
        let scale = self.preferences.scale;
        let source_radius = (16.0 * scale - 1.0).max(0.0);
        let is_running = self.library_execution.is_running(game.id());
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
        if self.route != Route::Library
            || self.launch_teleport.is_some()
            || self.installation_busy
            || self.library_mutation_busy()
        {
            cx.notify();
            return;
        }
        if hold.is_running || self.library_execution.is_running(hold.game.id()) {
            self.start_or_stop_game(&hold.game, cx);
            return;
        }
        let source_bounds = self
            .library_runtime
            .portrait_bounds
            .borrow()
            .get(&hold.identity)
            .copied()
            .filter(|&b| has_valid_bounds(b))
            .unwrap_or(hold.source_bounds);
        let cached_image = artwork::cached_cover(hold.game.info.cover_url.as_deref());
        let shard_colors = if hold.effect == LaunchEffect::Shatter {
            sample_cover_shards(cached_image.as_deref())
        } else {
            Vec::new()
        };
        let delay = teleport_delay_for(hold.effect);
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
            identity: hold.identity,
            game: hold.game,
            effect: hold.effect,
            source_bounds,
            source_radius: hold.source_radius,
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

    /// Computes card wobble / scale distortion for active card hold effects.
    pub(crate) fn card_hold_transform(&self, game: &LibraryGame) -> (f32, f32, f32) {
        let Some((effect, p)) = self.active_hold_for(game) else {
            return (1.0, 0.0, 0.0);
        };
        if self.preferences.reduce_motion {
            return (1.0, 0.0, 0.0);
        }
        match effect {
            LaunchEffect::Shrink => {
                let s = (1.0 - (p / 0.875).clamp(0.0, 1.0).powi(2)).max(0.02);
                (s, 0.0, 0.0)
            }
            LaunchEffect::Shatter if p >= 0.12 => {
                let amp = if p < 0.40 {
                    0.7
                } else if p < 0.70 {
                    1.8
                } else {
                    3.2
                };
                let phase = (p * 48.0).sin();
                (1.0, phase * amp, (p * 37.0).cos() * amp * 0.4)
            }
            _ => (1.0, 0.0, 0.0),
        }
    }

    /// Paints the active card-hold visual overlay across the cover bounds.
    pub(crate) fn card_hold_overlay(
        &self,
        game: &LibraryGame,
        inner_radius: f32,
        cover_outer_border: bool,
        cover_size: (f32, f32),
        cx: &App,
    ) -> Option<AnyElement> {
        let (effect, p) = self.active_hold_for(game)?;
        let colors = palette(cx);
        let accent = colors.accent;
        let reduced = self.preferences.reduce_motion;
        let elapsed_secs = self
            .cover_hold
            .as_ref()
            .map(|h| h.started_at.elapsed().as_secs_f32())
            .unwrap_or(0.0);
        let show_penguin = effect == LaunchEffect::Penguin && !reduced;
        let tux_progress = if show_penguin {
            cubic_bezier(0.3, 0.7, 0.35, 1.0, p)
        } else {
            0.0
        };

        Some(
            div()
                .id("cover-hold-effect-overlay")
                .absolute()
                .when(cover_outer_border, |d| {
                    d.top(px(-1.)).right(px(-1.)).bottom(px(-1.)).left(px(-1.))
                })
                .when(!cover_outer_border, |d| d.inset_0())
                .rounded(px(inner_radius))
                .overflow_hidden()
                .child(
                    canvas(
                        |_, _, _| {},
                        move |rect, _, window, _| {
                            let x = f32::from(rect.origin.x);
                            let y = f32::from(rect.origin.y);
                            let w = f32::from(rect.size.width);
                            let h = f32::from(rect.size.height);
                            match effect {
                                LaunchEffect::Shatter => {
                                    let seg_fn = |_idx: usize| -> f32 {
                                        if reduced {
                                            1.0
                                        } else {
                                            (p / 0.53).clamp(0.0, 1.0)
                                        }
                                    };
                                    paint_polylines(
                                        window,
                                        rect,
                                        cover_crack_segments(),
                                        17,
                                        seg_fn,
                                        2.0,
                                        rgba_with_alpha(0x000000, 0.8),
                                    );
                                    paint_polylines(
                                        window,
                                        rect,
                                        cover_crack_segments(),
                                        17,
                                        seg_fn,
                                        1.1,
                                        rgba_with_alpha(mix_rgb(accent, 0xffffff, 0.45), 0.95),
                                    );
                                }
                                LaunchEffect::Smooth => {
                                    window.paint_quad(
                                        fill(
                                            rect,
                                            linear_gradient(
                                                0.0,
                                                linear_color_stop(
                                                    rgba_with_alpha(accent, 0.22 * p),
                                                    0.0,
                                                ),
                                                linear_color_stop(
                                                    rgba_with_alpha(accent, 0.0),
                                                    0.55,
                                                ),
                                            ),
                                        )
                                        .corner_radii(Corners::all(px(inner_radius))),
                                    );
                                    paint_progress_perimeter(window, rect, inner_radius, accent, p);
                                }
                                LaunchEffect::Particles => {
                                    if !reduced {
                                        for part in hold_particles() {
                                            let local_t = ((p * 1.2 - part.delay) / part.duration)
                                                .clamp(0.0, 1.0);
                                            if local_t <= 0.01 || local_t >= 0.99 {
                                                continue;
                                            }
                                            let alpha = if local_t < 0.18 {
                                                local_t / 0.18
                                            } else {
                                                1.0 - (local_t - 0.18) / 0.82
                                            };
                                            let px_x = x + part.left * w + part.dx * local_t;
                                            let px_y = y + part.top * h + part.dy * local_t;
                                            let r = part.size * (0.4 + 0.9 * (1.0 - local_t));
                                            window.paint_quad(
                                                fill(
                                                    Bounds {
                                                        origin: point(px(px_x - r), px(px_y - r)),
                                                        size: size(px(r * 2.0), px(r * 2.0)),
                                                    },
                                                    rgba_with_alpha(
                                                        mix_rgb(accent, 0xffffff, 0.45),
                                                        alpha,
                                                    ),
                                                )
                                                .corner_radii(Corners::all(px(r))),
                                            );
                                        }
                                    }
                                    paint_progress_perimeter(window, rect, inner_radius, accent, p);
                                }
                                LaunchEffect::Freeze => {
                                    if !reduced {
                                        paint_freeze_overlay(
                                            window,
                                            rect,
                                            inner_radius,
                                            p,
                                            None,
                                            elapsed_secs,
                                        );
                                    } else {
                                        paint_progress_perimeter(
                                            window,
                                            rect,
                                            inner_radius,
                                            0x74dbff,
                                            p,
                                        );
                                    }
                                }
                                LaunchEffect::Aquarium => {
                                    paint_water_fill(
                                        window,
                                        rect,
                                        inner_radius,
                                        p,
                                        elapsed_secs,
                                        reduced,
                                    );
                                }
                                LaunchEffect::Penguin if reduced => {
                                    paint_progress_perimeter(window, rect, inner_radius, accent, p);
                                }
                                _ => {}
                            }
                        },
                    )
                    .size_full(),
                )
                .when(show_penguin, |d| {
                    d.child(tux_peek_element(
                        cover_size.0,
                        cover_size.1,
                        tux_progress,
                        0.0,
                        0.0,
                        Point::default(),
                    ))
                })
                .into_any_element(),
        )
    }

    /// Full-window launch teleport overlay rendered above library and game details.
    pub(crate) fn launch_teleport_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let tp = self.launch_teleport.as_ref()?;
        let colors = palette(cx);
        let accent = colors.accent;
        let accent_light = mix_rgb(accent, 0xffffff, 0.48);
        let scale = self.preferences.scale;
        let reduced = self.preferences.reduce_motion;

        let vp = window.bounds().size;
        let vp_w = f32::from(vp.width).max(320.0);
        let vp_h = f32::from(vp.height).max(280.0);
        let target_h = (vp_h * 0.52).min(380.0).max(160.0);
        let target_w = target_h * (2.0 / 3.0);
        let target_top = ((vp_h - target_h) * 0.5 - 84.0)
            .max(60.0)
            .min((vp_h - target_h - 196.0).max(58.0));
        let target_left = (vp_w - target_w) * 0.5;
        // On whole device pixels, where the cover is sharp whenever it does not move.
        let device = window.scale_factor();
        let [target_left, target_top, target_w, target_h] =
            [target_left, target_top, target_w, target_h]
                .map(|value| f32::from(whole_pixel(px(value), device)));
        let base_target = Bounds {
            origin: point(px(target_left), px(target_top)),
            size: size(px(target_w), px(target_h)),
        };

        let elapsed = tp.started_at.elapsed().as_secs_f32();
        let delay_secs = tp.delay.as_secs_f32().max(0.001);
        let countdown_progress = (elapsed / delay_secs).clamp(0.0, 1.0);
        let landed_secs = tp.landed_at.map(|at| at.elapsed().as_secs_f32());
        let float_dy = match (landed_secs, reduced) {
            (Some(ls), false) => cover_float(ls),
            _ => 0.0,
        };
        let floating_target = Bounds {
            origin: point(px(target_left), px(target_top + float_dy)),
            size: size(px(target_w), px(target_h)),
        };

        let effect = tp.effect;
        let source_bounds = tp.source_bounds;
        let source_radius = tp.source_radius;
        let shard_colors = tp.shard_colors.clone();
        let cover_image = artwork::cached_cover(tp.game.info.cover_url.as_deref());

        let stage_fade = landed_secs
            .map(|ls| (ls / 0.45).clamp(0.0, 1.0))
            .unwrap_or(0.0);
        let msg_top = target_top + target_h + 20.0;
        let cancel_top = target_top + target_h + 122.0;

        let starting_text = self
            .i18n
            .section("ui-cover-launch-teleport", "starting_game");
        let cancel_text = self.i18n.section("ui-cover-launch-teleport", "cancel");
        let game_name = tp.game.info.name.clone();

        // Compute Tux position & wink animation when effect == LaunchEffect::Penguin
        let penguin_overlay = if effect == LaunchEffect::Penguin && !reduced {
            let glide_t = cubic_bezier_ease((elapsed / 0.50).clamp(0.0, 1.0));
            let active_rect = if landed_secs.is_some() {
                floating_target
            } else {
                lerp_bounds(source_bounds, base_target, glide_t)
            };
            let cover_radius = lerp_f32(source_radius, 12.0, glide_t);
            let retract_t = ((elapsed - 0.55) / 2.0).clamp(0.0, 1.0);
            let slide_out = if retract_t > 0.62 {
                cubic_bezier(
                    0.55,
                    0.0,
                    0.6,
                    1.0,
                    ((retract_t - 0.62) / 0.38).clamp(0.0, 1.0),
                )
            } else {
                0.0
            };
            let ease_in_out = |u: f32| cubic_bezier(0.42, 0.0, 0.58, 1.0, u);
            let lid_scale = if (0.14..0.20).contains(&retract_t) {
                ease_in_out((retract_t - 0.14) / 0.06)
            } else if (0.20..=0.31).contains(&retract_t) {
                1.0
            } else if (0.31..0.38).contains(&retract_t) {
                1.0 - ease_in_out((retract_t - 0.31) / 0.07)
            } else {
                0.0
            };
            let lash_alpha = if (0.18..0.20).contains(&retract_t) {
                ease_in_out((retract_t - 0.18) / 0.02)
            } else if (0.20..=0.31).contains(&retract_t) {
                1.0
            } else if (0.31..0.33).contains(&retract_t) {
                1.0 - ease_in_out((retract_t - 0.31) / 0.02)
            } else {
                0.0
            };
            Some((
                active_rect,
                cover_radius,
                1.0 - slide_out,
                lid_scale,
                lash_alpha,
            ))
        } else {
            None
        };

        Some(
            div()
                .id("cover-launch-overlay")
                .debug_selector(|| "cover-launch-overlay".into())
                .occlude()
                .absolute()
                .top(px(50.))
                .bottom_0()
                .left_0()
                .right_0()
                .bg(rgba(0x05060ae6))
                .overflow_hidden()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .child(
                    canvas(
                        |_, _, _| {},
                        move |_overlay_bounds, _, window, _| {
                            // Diffused accent aura and rotating rays behind the landed cover.
                            if stage_fade > 0.01 {
                                let tc = floating_target.center();
                                let aura_scale = if reduced {
                                    1.0
                                } else {
                                    1.0 + 0.03 * (elapsed * std::f32::consts::TAU / 3.2).sin()
                                };
                                paint_cover_aura(
                                    window,
                                    tc,
                                    target_w * 0.95 * aura_scale,
                                    accent,
                                    stage_fade,
                                );
                                if !reduced {
                                    let rot = (elapsed / 22.0) * std::f32::consts::TAU;
                                    paint_rotating_rays(
                                        window,
                                        tc,
                                        target_w * 1.06,
                                        accent,
                                        stage_fade,
                                        rot,
                                    );
                                }
                            }

                            if reduced {
                                paint_cover_launch_shadow(
                                    window,
                                    floating_target,
                                    12.0,
                                    accent,
                                    1.0,
                                );
                                paint_cover_artwork(
                                    window,
                                    floating_target,
                                    12.0,
                                    cover_image.as_ref(),
                                    1.0,
                                );
                                return;
                            }

                            match effect {
                                LaunchEffect::Smooth | LaunchEffect::Penguin => {
                                    let t = cubic_bezier_ease((elapsed / 0.50).clamp(0.0, 1.0));
                                    let rect = if landed_secs.is_some() {
                                        floating_target
                                    } else {
                                        lerp_bounds(source_bounds, base_target, t)
                                    };
                                    let radius = lerp_f32(source_radius, 12.0, t);
                                    paint_cover_launch_shadow(window, rect, radius, accent, t);
                                    paint_cover_artwork(
                                        window,
                                        rect,
                                        radius,
                                        cover_image.as_ref(),
                                        1.0,
                                    );
                                }
                                LaunchEffect::Shrink => {
                                    let raw = (elapsed / 0.50).clamp(0.0, 1.0);
                                    let s = if raw >= 1.0 {
                                        1.0
                                    } else {
                                        let e = cubic_bezier_ease(raw);
                                        if e < 0.8 {
                                            lerp_f32(0.02, 1.05, e / 0.8)
                                        } else {
                                            lerp_f32(1.05, 1.0, (e - 0.8) / 0.2)
                                        }
                                    };
                                    let rect = if raw >= 1.0 {
                                        floating_target
                                    } else {
                                        let tw = target_w * s;
                                        let th = target_h * s;
                                        let cx = target_left + target_w * 0.5;
                                        let cy = target_top + target_h * 0.5;
                                        Bounds {
                                            origin: point(px(cx - tw * 0.5), px(cy - th * 0.5)),
                                            size: size(px(tw), px(th)),
                                        }
                                    };
                                    let radius = 12.0 * s.min(1.0);
                                    paint_cover_launch_shadow(window, rect, radius, accent, raw);
                                    paint_cover_artwork(
                                        window,
                                        rect,
                                        radius,
                                        cover_image.as_ref(),
                                        raw.clamp(0.2, 1.0),
                                    );
                                }
                                LaunchEffect::Shatter => {
                                    let t = (elapsed / 1.05).clamp(0.0, 1.0);
                                    if t < 1.0 {
                                        let sx = f32::from(source_bounds.origin.x);
                                        let sy = f32::from(source_bounds.origin.y);
                                        let sw = f32::from(source_bounds.size.width);
                                        let sh = f32::from(source_bounds.size.height);
                                        let pieces = shard_pieces();
                                        for (i, piece) in pieces.iter().enumerate() {
                                            let pt_t = ((t - piece.delay_t)
                                                / (1.0 - piece.delay_t).max(0.1))
                                            .clamp(0.0, 1.0);
                                            let ease_t = cubic_bezier_ease(pt_t);
                                            let explode_arc = (pt_t * std::f32::consts::PI).sin();
                                            let cur_cx = lerp_f32(
                                                sx + piece.cx * sw,
                                                target_left + piece.cx * target_w,
                                                ease_t,
                                            ) + piece.scatter_x * explode_arc;
                                            let cur_cy = lerp_f32(
                                                sy + piece.cy * sh,
                                                target_top + piece.cy * target_h,
                                                ease_t,
                                            ) + piece.scatter_y * explode_arc;
                                            let cur_w = lerp_f32(sw, target_w, ease_t);
                                            let cur_h = lerp_f32(sh, target_h, ease_t);
                                            let angle = piece.rot_deg.to_radians() * explode_arc;
                                            let (sin_a, cos_a) = angle.sin_cos();
                                            let color_rgb =
                                                shard_colors.get(i).copied().unwrap_or(0x2a3d78);
                                            let shard_alpha = if pt_t > 0.85 {
                                                1.0 - (pt_t - 0.85) / 0.15
                                            } else {
                                                1.0
                                            };

                                            let mut tri = PathBuilder::fill();
                                            let mut edge = PathBuilder::stroke(px(1.2));
                                            for (vi, &(vx, vy)) in piece.v.iter().enumerate() {
                                                let lx = (vx - piece.cx) * cur_w;
                                                let ly = (vy - piece.cy) * cur_h;
                                                let rx = lx * cos_a - ly * sin_a + cur_cx;
                                                let ry = lx * sin_a + ly * cos_a + cur_cy;
                                                let pt = point(px(rx), px(ry));
                                                if vi == 0 {
                                                    tri.move_to(pt);
                                                    edge.move_to(pt);
                                                } else {
                                                    tri.line_to(pt);
                                                    edge.line_to(pt);
                                                }
                                            }
                                            if let Ok(path) = tri.build() {
                                                window.paint_path(
                                                    path,
                                                    rgba_with_alpha(color_rgb, shard_alpha),
                                                );
                                            }
                                            if let Ok(epath) = edge.build() {
                                                window.paint_path(
                                                    epath,
                                                    rgba_with_alpha(
                                                        accent_light,
                                                        0.55 * shard_alpha,
                                                    ),
                                                );
                                            }
                                        }
                                    }
                                    if t >= 0.82 {
                                        let cover_alpha = ((t - 0.82) / 0.18).clamp(0.0, 1.0);
                                        paint_cover_launch_shadow(
                                            window,
                                            floating_target,
                                            12.0,
                                            accent,
                                            cover_alpha,
                                        );
                                        paint_cover_artwork(
                                            window,
                                            floating_target,
                                            12.0,
                                            cover_image.as_ref(),
                                            cover_alpha,
                                        );
                                    }
                                }
                                LaunchEffect::Particles => {
                                    let t = (elapsed / 0.95).clamp(0.0, 1.0);
                                    if t < 1.0 {
                                        let sx = f32::from(source_bounds.origin.x);
                                        let sy = f32::from(source_bounds.origin.y);
                                        let sw = f32::from(source_bounds.size.width);
                                        let sh = f32::from(source_bounds.size.height);
                                        for tile in transport_tiles() {
                                            let lt = ((t - tile.delay_t)
                                                / (1.0 - tile.delay_t).max(0.1))
                                            .clamp(0.0, 1.0);
                                            let (tx, ty, tw, th) = if lt < 0.35 {
                                                let p = cubic_bezier_ease(lt / 0.35);
                                                let base_x = sx + tile.col as f32 * (sw / 4.0);
                                                let base_y = sy + tile.row as f32 * (sh / 6.0);
                                                let s = lerp_f32(1.0, tile.scatter_scale, p);
                                                (
                                                    base_x + tile.scatter_dx * p,
                                                    base_y + tile.scatter_dy * p,
                                                    (sw / 4.0) * s,
                                                    (sh / 6.0) * s,
                                                )
                                            } else {
                                                let p = cubic_bezier_ease((lt - 0.35) / 0.65);
                                                let sc_x = sx
                                                    + tile.col as f32 * (sw / 4.0)
                                                    + tile.scatter_dx;
                                                let sc_y = sy
                                                    + tile.row as f32 * (sh / 6.0)
                                                    + tile.scatter_dy;
                                                let dst_x = target_left
                                                    + tile.col as f32 * (target_w / 4.0);
                                                let dst_y =
                                                    target_top + tile.row as f32 * (target_h / 6.0);
                                                let s = lerp_f32(tile.scatter_scale, 1.0, p);
                                                let w0 = lerp_f32(sw / 4.0, target_w / 4.0, p) * s;
                                                let h0 = lerp_f32(sh / 6.0, target_h / 6.0, p) * s;
                                                (
                                                    lerp_f32(sc_x, dst_x, p),
                                                    lerp_f32(sc_y, dst_y, p),
                                                    w0,
                                                    h0,
                                                )
                                            };
                                            let tile_rect = Bounds {
                                                origin: point(px(tx), px(ty)),
                                                size: size(px(tw.max(2.0)), px(th.max(2.0))),
                                            };
                                            let full_bounds = Bounds {
                                                origin: point(
                                                    px(tx - tile.col as f32 * tw),
                                                    px(ty - tile.row as f32 * th),
                                                ),
                                                size: size(px(tw * 4.0), px(th * 6.0)),
                                            };
                                            // The nearest whole pixels: neighbours stay together
                                            // and end exactly on the cover that replaces them.
                                            let plane = artwork_plane(
                                                full_bounds.map(|side| whole_pixel(side, device)),
                                                device,
                                            );
                                            window.with_content_mask(
                                                Some(ContentMask { bounds: tile_rect }),
                                                |window| {
                                                    if let Some(ref img) = cover_image {
                                                        let _ = window.paint_image_unsnapped(
                                                            plane,
                                                            tile_rect,
                                                            Corners::all(px(3.0)),
                                                            img.clone(),
                                                            0,
                                                            false,
                                                        );
                                                    } else {
                                                        window.paint_quad(fill(
                                                            tile_rect,
                                                            rgb(0x284085),
                                                        ));
                                                    }
                                                },
                                            );
                                        }
                                    } else {
                                        paint_cover_launch_shadow(
                                            window,
                                            floating_target,
                                            12.0,
                                            accent,
                                            1.0,
                                        );
                                        paint_cover_artwork(
                                            window,
                                            floating_target,
                                            12.0,
                                            cover_image.as_ref(),
                                            1.0,
                                        );
                                    }
                                }
                                LaunchEffect::Freeze => {
                                    let t = cubic_bezier_ease((elapsed / 0.90).clamp(0.0, 1.0));
                                    let rect = if landed_secs.is_some() {
                                        floating_target
                                    } else {
                                        lerp_bounds(source_bounds, base_target, t)
                                    };
                                    let radius = lerp_f32(source_radius, 12.0, t);
                                    window.paint_shadows(
                                        rect,
                                        Corners::all(px(radius)),
                                        &[BoxShadow {
                                            color: rgba_with_alpha(0x74dbff, 0.42).into(),
                                            offset: point(px(0.), px(14.)),
                                            blur_radius: px(28.),
                                            spread_radius: px(0.),
                                        }],
                                    );
                                    paint_cover_artwork(
                                        window,
                                        rect,
                                        radius,
                                        cover_image.as_ref(),
                                        1.0,
                                    );
                                    paint_freeze_overlay(
                                        window,
                                        rect,
                                        radius,
                                        1.0,
                                        landed_secs,
                                        elapsed,
                                    );
                                }
                                LaunchEffect::Aquarium => {
                                    let t = (elapsed / 0.95).clamp(0.0, 1.0);
                                    let rect = if landed_secs.is_some() {
                                        floating_target
                                    } else {
                                        base_target
                                    };
                                    if t < 1.0 {
                                        let sc = source_bounds.center();
                                        let tc = rect.center();
                                        let sx = f32::from(sc.x);
                                        let sy = f32::from(sc.y);
                                        let tx = f32::from(tc.x);
                                        let ty = f32::from(tc.y) - target_h * 0.28;
                                        let mx = (sx + tx) * 0.5;
                                        let my = sy.min(ty) - 95.0;
                                        let stream_alpha =
                                            (1.0 - (t - 0.72).max(0.0) / 0.28).clamp(0.0, 1.0);
                                        for (w_px, col) in [
                                            (28.0, rgba_with_alpha(0x2eaff0, 0.72 * stream_alpha)),
                                            (7.0, rgba_with_alpha(0xb8f0ff, 0.85 * stream_alpha)),
                                        ] {
                                            let mut stream = PathBuilder::stroke(px(w_px));
                                            stream.move_to(point(px(sx), px(sy)));
                                            stream.cubic_bezier_to(
                                                point(px(tx), px(ty)),
                                                point(px(mx), px(my)),
                                                point(px(lerp_f32(mx, tx, 0.65)), px(ty - 40.0)),
                                            );
                                            if let Ok(path) = stream.build() {
                                                window.paint_path(path, col);
                                            }
                                        }
                                        // Ripple ring at landing base
                                        let ripple_r = 26.0 + ease_out(t) * 70.0;
                                        let ripple_rect = Bounds {
                                            origin: point(
                                                px(tx - ripple_r),
                                                px(ty + target_h * 0.25 - ripple_r * 0.35),
                                            ),
                                            size: size(px(ripple_r * 2.0), px(ripple_r * 0.7)),
                                        };
                                        window.paint_quad(stroke_box(
                                            ripple_rect,
                                            rgba_with_alpha(0xb5f2ff, 0.7 * (1.0 - t)),
                                            2.0,
                                            ripple_r,
                                        ));
                                    }
                                    paint_cover_launch_shadow(
                                        window,
                                        rect,
                                        12.0,
                                        accent,
                                        ((t - 0.4) / 0.6).clamp(0.0, 1.0),
                                    );
                                    paint_cover_artwork(
                                        window,
                                        rect,
                                        12.0,
                                        cover_image.as_ref(),
                                        t.clamp(0.15, 1.0),
                                    );
                                    let water_level = if t < 0.78 {
                                        (t / 0.78).clamp(0.0, 1.0)
                                    } else {
                                        1.0 - ((t - 0.78) / 0.22).clamp(0.0, 1.0)
                                    };
                                    if water_level > 0.02 {
                                        paint_water_fill(
                                            window,
                                            rect,
                                            12.0,
                                            water_level,
                                            elapsed,
                                            false,
                                        );
                                    }
                                }
                                LaunchEffect::Disabled => {}
                            }

                            // One-time soft feathered glass sheen crossing the landed cover
                            if let Some(ls) = landed_secs
                                && (0.15..=1.25).contains(&ls)
                            {
                                let st = ease_in_out_sheen((ls - 0.15) / 1.1);
                                let rect = floating_target;
                                let x = f32::from(rect.origin.x);
                                let y = f32::from(rect.origin.y);
                                let w = f32::from(rect.size.width);
                                let h = f32::from(rect.size.height);
                                let slant = h * 0.466; // matches CSS 115deg sweep
                                let sweep_center = lerp_f32(x - w * 0.55, x + w * 1.55 + slant, st);
                                let edge_fade = (st / 0.10).min((1.0 - st) / 0.10).clamp(0.0, 1.0);
                                window.with_content_mask(
                                    Some(ContentMask { bounds: rect }),
                                    |window| {
                                        for (band_frac, layer_alpha) in [
                                            (0.48_f32, 0.030_f32),
                                            (0.32, 0.050),
                                            (0.18, 0.072),
                                            (0.08, 0.078),
                                        ] {
                                            let half = w * band_frac * 0.5;
                                            let mut sheen = PathBuilder::fill();
                                            sheen.move_to(point(px(sweep_center - half), px(y)));
                                            sheen.line_to(point(px(sweep_center + half), px(y)));
                                            sheen.line_to(point(
                                                px(sweep_center - slant + half),
                                                px(y + h),
                                            ));
                                            sheen.line_to(point(
                                                px(sweep_center - slant - half),
                                                px(y + h),
                                            ));
                                            if let Ok(path) = sheen.build() {
                                                window.paint_path(
                                                    path,
                                                    rgba_with_alpha(
                                                        0xffffff,
                                                        layer_alpha * edge_fade,
                                                    ),
                                                );
                                            }
                                        }
                                    },
                                );
                            }
                        },
                    )
                    .size_full(),
                )
                .when_some(
                    penguin_overlay,
                    |d, (cover_rect, cover_radius, shown, lid_scale, lash_alpha)| {
                        // Layout takes the whole pixels; the drawing is moved by the rest.
                        let whole = cover_rect.origin.map(|value| whole_pixel(value, device));
                        let shift = cover_rect.origin - whole;
                        let cw = f32::from(cover_rect.size.width);
                        let ch = f32::from(cover_rect.size.height);
                        d.child(
                            div()
                                .absolute()
                                .left(whole.x)
                                .top(whole.y - whole_pixel(px(50.), device))
                                .w(px(cw))
                                .h(px(ch))
                                .rounded(px(cover_radius))
                                .overflow_hidden()
                                .child(tux_peek_element(
                                    cw, ch, shown, lid_scale, lash_alpha, shift,
                                )),
                        )
                    },
                )
                // Centered launch status banner ("Iniciando jogo..." + game title + countdown bar)
                .child(
                    div()
                        .id("cover-launch-message")
                        .debug_selector(|| "cover-launch-message".into())
                        .absolute()
                        .top(px((msg_top - 50.0).max(8.0)))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(14.))
                                .max_w(px(440.))
                                .min_w(px(280.))
                                .pl(px(12.))
                                .pr(px(18.))
                                .py(px(12.))
                                .rounded(px(18.))
                                .border_1()
                                .border_color(rgba(0xffffff1a))
                                .bg(rgba(0x12131cd1))
                                .shadow(vec![BoxShadow {
                                    color: rgba(0x00000073).into(),
                                    offset: point(px(0.), px(14.)),
                                    blur_radius: px(24.),
                                    spread_radius: px(0.),
                                }])
                                .child({
                                    let pulse = if reduced {
                                        1.0
                                    } else {
                                        0.5 - 0.5 * (elapsed * std::f32::consts::TAU / 1.8).cos()
                                    };
                                    let logo_opacity = 0.75 + 0.25 * pulse;
                                    let orbit_start = if reduced {
                                        -std::f32::consts::FRAC_PI_2
                                    } else {
                                        -std::f32::consts::FRAC_PI_2
                                            + (elapsed / 1.4) * std::f32::consts::TAU
                                    };
                                    div()
                                        .size(px(46.))
                                        .flex_shrink_0()
                                        .relative()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            div()
                                                .absolute()
                                                .inset_0()
                                                .rounded_full()
                                                .border_2()
                                                .border_color(
                                                    Hsla::from(rgb(accent)).opacity(0.14),
                                                ),
                                        )
                                        .child(
                                            canvas(
                                                |_, _, _| {},
                                                move |bounds, _, window, _| {
                                                    let c = bounds.center();
                                                    let cx = f32::from(c.x);
                                                    let cy = f32::from(c.y);
                                                    let r = (f32::from(bounds.size.width)
                                                        .min(f32::from(bounds.size.height))
                                                        * 0.5
                                                        - 1.0)
                                                        .max(4.0);
                                                    const DOTS: usize = 36;
                                                    let dot_r = 1.1;
                                                    for i in 0..DOTS {
                                                        let frac = i as f32 / (DOTS - 1) as f32;
                                                        let a = orbit_start
                                                            + frac * std::f32::consts::PI;
                                                        let px_c = cx + a.cos() * r;
                                                        let py_c = cy + a.sin() * r;
                                                        let tail = 0.22 + 0.78 * frac;
                                                        window.paint_quad(
                                                            fill(
                                                                Bounds {
                                                                    origin: point(
                                                                        px(px_c - dot_r),
                                                                        px(py_c - dot_r),
                                                                    ),
                                                                    size: size(
                                                                        px(dot_r * 2.0),
                                                                        px(dot_r * 2.0),
                                                                    ),
                                                                },
                                                                rgba_with_alpha(accent, tail),
                                                            )
                                                            .corner_radii(px(dot_r)),
                                                        );
                                                    }
                                                },
                                            )
                                            .absolute()
                                            .inset_0(),
                                        )
                                        .child(
                                            div()
                                                .opacity(logo_opacity)
                                                .child(crate::widgets::brand::logo(30.)),
                                        )
                                })
                                .child(
                                    div()
                                        .min_w(px(200.))
                                        .flex()
                                        .flex_col()
                                        .gap(px(3.))
                                        .child(
                                            div()
                                                .text_size(px(16. * scale))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(0xedf0fd))
                                                .child(starting_text),
                                        )
                                        .child(
                                            div()
                                                .text_ellipsis()
                                                .text_size(px(13. * scale))
                                                .text_color(rgb(accent_light))
                                                .child(game_name),
                                        )
                                        .child(
                                            div()
                                                .mt(px(5.))
                                                .w_full()
                                                .h(px(4.))
                                                .rounded_full()
                                                .bg(rgba(0xffffff1a))
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .h_full()
                                                        .w(relative(countdown_progress))
                                                        .rounded_full()
                                                        .bg(linear_gradient(
                                                            90.0,
                                                            linear_color_stop(
                                                                rgba_with_alpha(accent, 0.72),
                                                                0.0,
                                                            ),
                                                            linear_color_stop(
                                                                rgb(mix_rgb(
                                                                    accent, 0xffffff, 0.35,
                                                                )),
                                                                1.0,
                                                            ),
                                                        )),
                                                ),
                                        ),
                                ),
                        ),
                )
                // Cancel button below message banner
                .child(
                    div()
                        .absolute()
                        .top(px((cancel_top - 50.0).max(80.0)))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .id("cover-launch-cancel")
                                .debug_selector(|| "cover-launch-cancel".into())
                                .track_focus(&tp.cancel_focus)
                                .focusable()
                                .px(px(26.))
                                .py(px(9.))
                                .rounded_full()
                                .border_1()
                                .border_color(rgba(0xffffff24))
                                .bg(rgba(0xffffff0f))
                                .text_size(px(13. * scale))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xedf0fd))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgba(0xef444429)).border_color(rgba(0xef44448c)))
                                .child(cancel_text)
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.cancel_launch_teleport(cx);
                                    cx.stop_propagation();
                                }))
                                .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                                    if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                                        s.cancel_launch_teleport(cx);
                                        cx.stop_propagation();
                                    }
                                })),
                        ),
                )
                .into_any_element(),
        )
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests {
    use super::{Shell, cover_float};
    use crate::widgets::icons::Assets;
    use gpui::{AssetSource, Modifiers, MouseButton, px};
    use peligames_desktop::{connections::Service, interface::LaunchEffect, library::LibraryGame};
    use std::time::Duration;

    #[test]
    fn the_landed_cover_floats_as_in_the_original() {
        for (seconds, expected) in [(0., 0.), (0.8, -3.), (1.6, -6.), (2.4, -3.), (3.2, 0.)] {
            let offset = cover_float(seconds);
            assert!((offset - expected).abs() < 0.01, "{offset} at {seconds}s");
        }
        // No frame of a 180 Hz display moves the cover by a visible step.
        for frame in 0..1200 {
            let seconds = frame as f32 / 180.;
            assert!((cover_float(seconds + 1. / 180.) - cover_float(seconds)).abs() < 0.05);
        }
    }

    #[gpui::test]
    fn tux_layers_overlay_identically(cx: &mut gpui::TestAppContext) {
        for asset in [
            "tux-head-white.svg",
            "tux-head-dark.svg",
            "tux-head-beak.svg",
            "tux-head-beak-outline.svg",
        ] {
            let bytes = Assets.load(asset).unwrap().expect("tux asset exists");
            assert!(!bytes.is_empty(), "{asset} is non-empty");
        }

        let root = std::env::temp_dir().join(format!("peligames-tux-test-{}", std::process::id()));
        let game_dir = root.join("game");
        std::fs::create_dir_all(&game_dir).unwrap();
        std::fs::write(game_dir.join("game.exe"), b"MZ").unwrap();

        let services = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
        let mut game = LibraryGame::from_info(peligames_desktop::GameInfo {
            name: "Tux Test".into(),
            path: game_dir.to_string_lossy().into_owned(),
            app_id: None,
            cover_url: None,
            launcher: "PeliGames".into(),
        });
        game.executable = Some(game_dir.join("game.exe").to_string_lossy().into_owned());
        game.platform = Some("proton".into());
        services.add_library_entry(game).unwrap();

        let (view, cx) =
            cx.add_window_view(|window, cx| Shell::new(services, root.join("home"), window, cx));
        cx.update(|window, _| window.activate_window());
        cx.simulate_resize(gpui::size(px(1200.), px(900.)));
        view.update(cx, |s, cx| {
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64;
            let card = &mut s.connections.cards[Service::Discord.index()];
            card.connected = true;
            card.benefit = Some("booster".into());
            card.expires = Some(now_ms + 600_000);
            s.preferences.reduce_motion = false;
            s.preferences.interface.launch_effect = LaunchEffect::Penguin;
            s.library_runtime.loaded = true;
            s.connections.loaded = true;
            cx.notify();
        });
        cx.run_until_parked();
        let cover_0 = cx.debug_bounds("library-cover-0").unwrap();
        cx.simulate_mouse_down(cover_0.center(), MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        cx.background_executor
            .advance_clock(Duration::from_millis(260));
        cx.run_until_parked();
        cx.background_executor
            .advance_clock(Duration::from_millis(600));
        cx.run_until_parked();
        let head = cx
            .debug_bounds("tux-peek-head")
            .expect("tux head during hold");
        let w = cx.debug_bounds("tux-layer-white").expect("tux white layer");
        let d = cx.debug_bounds("tux-layer-dark").expect("tux dark layer");
        let b = cx.debug_bounds("tux-layer-beak").expect("tux beak layer");
        let o = cx
            .debug_bounds("tux-layer-beak-outline")
            .expect("tux outline layer");
        assert_eq!(w, head, "white layer must overlay tux head");
        assert_eq!(d, head, "dark layer must overlay tux head");
        assert_eq!(b, head, "beak layer must overlay tux head");
        assert_eq!(o, head, "beak outline layer must overlay tux head");

        // Advance into launch teleport and verify Tux layers still overlay identically while winking.
        cx.background_executor
            .advance_clock(Duration::from_millis(700));
        cx.run_until_parked();
        assert!(cx.debug_bounds("cover-launch-overlay").is_some());
        cx.background_executor
            .advance_clock(Duration::from_millis(950));
        cx.run_until_parked();
        let head_tp = cx
            .debug_bounds("tux-peek-head")
            .expect("tux head during teleport");
        assert_eq!(cx.debug_bounds("tux-layer-white").unwrap(), head_tp);
        assert_eq!(cx.debug_bounds("tux-layer-dark").unwrap(), head_tp);
        assert_eq!(cx.debug_bounds("tux-layer-beak").unwrap(), head_tp);
        assert_eq!(cx.debug_bounds("tux-layer-beak-outline").unwrap(), head_tp);
        let _ = std::fs::remove_dir_all(&root);
    }
}
