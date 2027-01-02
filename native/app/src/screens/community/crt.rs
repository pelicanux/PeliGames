//! Retro CRT frame styling, color tokens, and normalized Bezier outline matching `matrixChat.css`.
use gpui::{prelude::*, *};
use std::{cell::Cell, f32, rc::Rc};

pub use super::skin::*;

pub const CRT_FONT: &str = "Jersey 10";
pub const MONO_FONT: &str = "monospace";

pub const CRT_FRAME_BG: u32 = 0x090e12;
pub const CRT_STATUS_BG: u32 = 0x080d11;
pub const CRT_STAGE_BG: u32 = 0x070b0e;
pub const CRT_STATUS_BORDER: u32 = 0x24473b;
pub const CRT_TEXT: u32 = 0xbacbc2;
pub const CRT_MUTED: u32 = 0x8ea398;
pub const CRT_SUBTLE: u32 = 0x729882;
pub const CRT_DIM: u32 = 0x687d72;
pub const CRT_FOOTER_TEXT: u32 = 0x7c9085;
pub const CRT_GREEN: u32 = 0x62d694;
pub const CRT_MINT: u32 = 0xb4ffcd;
pub const CRT_YELLOW: u32 = 0xd6e562;
pub const CRT_RED_LIVE: u32 = 0xd83c3e;
pub const CRT_RED_LEAVE: u32 = 0xb3343a;
pub const CRT_DANGER_TEXT: u32 = 0xffb4bc;
pub const CRT_DANGER_BORDER: u32 = 0x8a4a56;
pub const CRT_DANGER_BG: u32 = 0x2a1418;
pub const CRT_LINK: u32 = 0x7fd6ff;
pub const CRT_PRESENCE_ONLINE: u32 = 0x62d694;
pub const CRT_PRESENCE_IDLE: u32 = 0xe4bd64;
pub const CRT_PRESENCE_DND: u32 = 0xed7f87;
pub const CRT_PRESENCE_OFFLINE: u32 = 0x687c71;

// Calculator LCD tokens
pub const LCD_TOP: u32 = 0x97a77f;
pub const LCD_BOTTOM: u32 = 0x7e916d;
pub const LCD_TEXT: u32 = 0x17271a;
pub const LCD_SUBTEXT: u32 = 0x263b29;
pub const LCD_BORDER: u32 = 0x19251c;
pub const LCD_FRAME: u32 = 0x283623;

#[derive(Clone, Debug)]
pub struct MenuAnchor {
    pub x: f32,
    pub y: f32,
}

pub fn user_initials(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return "??".into();
    }
    trimmed.chars().take(2).collect::<String>().to_uppercase()
}

pub fn presence_color(presence: peligames_desktop::matrix::MatrixPresence) -> u32 {
    use peligames_desktop::matrix::MatrixPresence;
    match presence {
        MatrixPresence::Online => CRT_PRESENCE_ONLINE,
        MatrixPresence::Idle => CRT_PRESENCE_IDLE,
        MatrixPresence::Dnd => CRT_PRESENCE_DND,
        MatrixPresence::Offline => CRT_PRESENCE_OFFLINE,
    }
}

/// The space that the casing takes on each side of the screen.
pub const CASING: (f32, f32) = (28., 22.);

/// Maps the normalized `screenShape` of `MatrixChatPanel.tsx` to the window. The edges have the
/// same width in every window, always outside what is inside `CASING`.
fn crt_curve_pt<F>(pt: &F, nx: f32, ny: f32) -> Point<Pixels>
where
    F: Fn(f32, f32) -> Point<Pixels>,
{
    const WIDE: f32 = 520.;
    const TALL: f32 = 300.;
    let near = |n: f32, edge: f32, length: f32| {
        if n < edge {
            (0., n * length)
        } else if n > 1. - edge {
            (1., (n - 1.) * length)
        } else {
            (n, 0.)
        }
    };
    let ((x, right), (y, down)) = (near(nx, 0.20, WIDE), near(ny, 0.25, TALL));
    pt(x, y) + point(px(right), px(down))
}

/// Appends the 8-segment curved CRT perimeter (`screenShape` from `MatrixChatPanel.tsx`) to `builder`.
fn trace_crt_screen_shape(builder: &mut PathBuilder, bounds: Bounds<Pixels>) {
    let x0 = f32::from(bounds.origin.x);
    let y0 = f32::from(bounds.origin.y);
    let w = f32::from(bounds.size.width).max(1.0);
    let h = f32::from(bounds.size.height).max(1.0);
    let pt = |nx: f32, ny: f32| point(px(x0 + nx * w), px(y0 + ny * h));
    let s = |nx: f32, ny: f32| crt_curve_pt(&pt, nx, ny);

    builder.move_to(s(0.10, 0.04));
    builder.cubic_bezier_to(s(0.90, 0.04), s(0.30, 0.013333), s(0.70, 0.013333));
    builder.cubic_bezier_to(s(0.972, 0.14), s(0.953333, 0.047111), s(0.965333, 0.08));
    builder.cubic_bezier_to(s(0.972, 0.86), s(0.992, 0.32), s(0.992, 0.68));
    builder.cubic_bezier_to(s(0.90, 0.96), s(0.965333, 0.92), s(0.953333, 0.952889));
    builder.cubic_bezier_to(s(0.10, 0.96), s(0.70, 0.986667), s(0.30, 0.986667));
    builder.cubic_bezier_to(s(0.028, 0.86), s(0.046667, 0.952889), s(0.034667, 0.92));
    builder.cubic_bezier_to(s(0.028, 0.14), s(0.008, 0.68), s(0.008, 0.32));
    builder.cubic_bezier_to(s(0.10, 0.04), s(0.034667, 0.08), s(0.046667, 0.047111));
}

/// Paints the retro CRT monitor outer casing ("moldura"), corner bezel facets, and recessed glass fill.
pub fn crt_moldura_backdrop(accent: u32) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x0 = f32::from(bounds.origin.x);
            let y0 = f32::from(bounds.origin.y);
            let w = f32::from(bounds.size.width).max(1.0);
            let h = f32::from(bounds.size.height).max(1.0);
            let pt = |nx: f32, ny: f32| point(px(x0 + nx * w), px(y0 + ny * h));

            // Subtle faceted corner bevels on the outer dark casing matching `.matrix-terminal-frame`
            let facet_fill = rgba(0x1b233044);
            let facet_edge = rgba(0x2d3a4d38);
            let corners: [[(f32, f32); 3]; 8] = [
                [(0.0, 0.0), (0.09, 0.0), (0.0, 0.16)],
                [(0.09, 0.0), (0.045, 0.07), (0.0, 0.16)],
                [(1.0, 0.0), (0.91, 0.0), (1.0, 0.16)],
                [(0.91, 0.0), (0.955, 0.07), (1.0, 0.16)],
                [(0.0, 1.0), (0.09, 1.0), (0.0, 0.84)],
                [(0.09, 1.0), (0.045, 0.93), (0.0, 0.84)],
                [(1.0, 1.0), (0.91, 1.0), (1.0, 0.84)],
                [(0.91, 1.0), (0.955, 0.93), (1.0, 0.84)],
            ];
            for tri in corners {
                let mut fb = PathBuilder::fill();
                fb.move_to(pt(tri[0].0, tri[0].1));
                fb.line_to(pt(tri[1].0, tri[1].1));
                fb.line_to(pt(tri[2].0, tri[2].1));
                fb.line_to(pt(tri[0].0, tri[0].1));
                if let Ok(path) = fb.build() {
                    window.paint_path(path, facet_fill);
                }
                let mut sb = PathBuilder::stroke(px(1.0));
                sb.move_to(pt(tri[0].0, tri[0].1));
                sb.line_to(pt(tri[1].0, tri[1].1));
                sb.line_to(pt(tri[2].0, tri[2].1));
                if let Ok(path) = sb.build() {
                    window.paint_path(path, facet_edge);
                }
            }

            // Soft ambient glow behind the curved CRT bezel
            let mut halo = PathBuilder::stroke(px(5.0));
            trace_crt_screen_shape(&mut halo, bounds);
            if let Ok(path) = halo.build() {
                window.paint_path(path, Hsla::from(rgb(accent)).opacity(0.035));
            }

            // Fill the curved CRT glass interior cleanly so inner panels rest inside the curved tube.
            let mut tube = PathBuilder::fill();
            trace_crt_screen_shape(&mut tube, bounds);
            if let Ok(path) = tube.build() {
                window.paint_path(path, rgb(CRT_FRAME_BG));
            }
        },
    )
    .size_full()
    .into_any_element()
}

fn paint_solid_moldura_mask(bounds: Bounds<Pixels>, window: &mut Window) {
    let x0 = f32::from(bounds.origin.x);
    let y0 = f32::from(bounds.origin.y);
    let w = f32::from(bounds.size.width).max(1.0);
    let h = f32::from(bounds.size.height).max(1.0);
    let pt = |nx: f32, ny: f32| point(px(x0 + nx * w), px(y0 + ny * h));
    let s = |nx: f32, ny: f32| crt_curve_pt(&pt, nx, ny);

    let bezel_fill = rgb(0x0c1118);
    let tl = s(0.028, 0.14);
    let tc_l = s(0.10, 0.04);
    let tc_r = s(0.90, 0.04);
    let tr = s(0.972, 0.14);
    let br = s(0.972, 0.86);
    let bc_r = s(0.90, 0.96);
    let bc_l = s(0.10, 0.96);
    let bl = s(0.028, 0.86);

    // Top exterior mask strip (plus outer corner rectangles up to tl.y / tr.y).
    let mut top = PathBuilder::fill();
    top.move_to(pt(0.0, 0.0));
    top.line_to(pt(1.0, 0.0));
    top.line_to(point(pt(1.0, 0.0).x, tr.y));
    top.line_to(tr);
    top.cubic_bezier_to(tc_r, s(0.965333, 0.08), s(0.953333, 0.047111));
    top.cubic_bezier_to(tc_l, s(0.70, 0.013333), s(0.30, 0.013333));
    top.cubic_bezier_to(tl, s(0.046667, 0.047111), s(0.034667, 0.08));
    top.line_to(point(pt(0.0, 0.0).x, tl.y));
    top.line_to(pt(0.0, 0.0));
    if let Ok(path) = top.build() {
        window.paint_path(path, bezel_fill);
    }

    // Bottom exterior mask strip.
    let mut bottom = PathBuilder::fill();
    bottom.move_to(pt(0.0, 1.0));
    bottom.line_to(point(pt(0.0, 1.0).x, bl.y));
    bottom.line_to(bl);
    bottom.cubic_bezier_to(bc_l, s(0.034667, 0.92), s(0.046667, 0.952889));
    bottom.cubic_bezier_to(bc_r, s(0.30, 0.986667), s(0.70, 0.986667));
    bottom.cubic_bezier_to(br, s(0.953333, 0.952889), s(0.965333, 0.92));
    bottom.line_to(point(pt(1.0, 1.0).x, br.y));
    bottom.line_to(pt(1.0, 1.0));
    bottom.line_to(pt(0.0, 1.0));
    if let Ok(path) = bottom.build() {
        window.paint_path(path, bezel_fill);
    }

    // Left exterior mask strip (overlaps opaque outer corners with zero seam).
    let mut left = PathBuilder::fill();
    left.move_to(pt(0.0, 0.0));
    left.line_to(point(tl.x, pt(0.0, 0.0).y));
    left.line_to(tl);
    left.cubic_bezier_to(bl, s(0.008, 0.32), s(0.008, 0.68));
    left.line_to(point(bl.x, pt(0.0, 1.0).y));
    left.line_to(pt(0.0, 1.0));
    left.line_to(pt(0.0, 0.0));
    if let Ok(path) = left.build() {
        window.paint_path(path, bezel_fill);
    }

    // Right exterior mask strip.
    let mut right = PathBuilder::fill();
    right.move_to(pt(1.0, 0.0));
    right.line_to(pt(1.0, 1.0));
    right.line_to(point(br.x, pt(1.0, 1.0).y));
    right.line_to(br);
    right.cubic_bezier_to(tr, s(0.992, 0.68), s(0.992, 0.32));
    right.line_to(point(tr.x, pt(1.0, 0.0).y));
    right.line_to(pt(1.0, 0.0));
    if let Ok(path) = right.build() {
        window.paint_path(path, bezel_fill);
    }

    // Solid outer corner bevel facets strictly outside the curved tube perimeter.
    let facet_fill = rgb(0x111722);
    let corner_wedges: [(
        Point<Pixels>,
        Point<Pixels>,
        Point<Pixels>,
        Point<Pixels>,
        Point<Pixels>,
        Point<Pixels>,
    ); 4] = [
        (
            pt(0.0, 0.0),
            point(tc_l.x, pt(0.0, 0.0).y),
            tc_l,
            s(0.046667, 0.047111),
            s(0.034667, 0.08),
            tl,
        ),
        (
            pt(1.0, 0.0),
            point(pt(1.0, 0.0).x, tr.y),
            tr,
            s(0.965333, 0.08),
            s(0.953333, 0.047111),
            tc_r,
        ),
        (
            pt(1.0, 1.0),
            point(bc_r.x, pt(1.0, 1.0).y),
            bc_r,
            s(0.953333, 0.952889),
            s(0.965333, 0.92),
            br,
        ),
        (
            pt(0.0, 1.0),
            point(pt(0.0, 1.0).x, bl.y),
            bl,
            s(0.034667, 0.92),
            s(0.046667, 0.952889),
            bc_l,
        ),
    ];
    for (outer, adj1, p0, c1, c2, p1) in corner_wedges {
        let mid = point(
            px(0.125 * f32::from(p0.x)
                + 0.375 * f32::from(c1.x)
                + 0.375 * f32::from(c2.x)
                + 0.125 * f32::from(p1.x)),
            px(0.125 * f32::from(p0.y)
                + 0.375 * f32::from(c1.y)
                + 0.375 * f32::from(c2.y)
                + 0.125 * f32::from(p1.y)),
        );
        let adj2 = if (f32::from(adj1.y) - f32::from(outer.y)).abs() < 0.5 {
            point(outer.x, p1.y)
        } else {
            point(p1.x, outer.y)
        };
        let mut wf = PathBuilder::fill();
        wf.move_to(outer);
        wf.line_to(adj1);
        wf.line_to(p0);
        wf.cubic_bezier_to(p1, c1, c2);
        wf.line_to(adj2);
        wf.line_to(outer);
        if let Ok(path) = wf.build() {
            window.paint_path(path, facet_fill);
        }
        let mut ridge = PathBuilder::stroke(px(1.0));
        ridge.move_to(outer);
        ridge.line_to(mid);
        if let Ok(path) = ridge.build() {
            window.paint_path(path, rgb(0x202b3a));
        }
    }
}

/// Paints optional retro phosphor scanlines (skipping any shared-screen rectangle), a solid
/// opaque outer casing mask ("moldura"), and the curved CRT perimeter outline.
pub fn crt_bezel_overlay(
    accent: u32,
    show_scanlines: bool,
    exclude_scanlines: Rc<Cell<Option<Bounds<Pixels>>>>,
) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x0 = f32::from(bounds.origin.x);
            let y0 = f32::from(bounds.origin.y);
            let w = f32::from(bounds.size.width).max(1.0);
            let h = f32::from(bounds.size.height).max(1.0);

            if show_scanlines {
                let scan_alpha = hsla(0.0, 0.0, 0.0, 0.13);
                let inset_x = (w * 0.015).max(10.0);
                let inset_y = (h * 0.022).max(12.0);
                let left_x = x0 + inset_x;
                let right_x = x0 + w - inset_x;
                let ex = exclude_scanlines.get();
                let mut sy = y0 + inset_y;
                let end_y = y0 + h - inset_y;
                while sy < end_y {
                    if let Some(ex) = ex
                        && sy >= f32::from(ex.top())
                        && sy < f32::from(ex.bottom())
                    {
                        let l_end = f32::from(ex.left()).clamp(left_x, right_x);
                        if l_end - left_x >= 1.0 {
                            window.paint_quad(fill(
                                Bounds::new(
                                    point(px(left_x), px(sy)),
                                    size(px(l_end - left_x), px(1.0)),
                                ),
                                scan_alpha,
                            ));
                        }
                        let r_start = f32::from(ex.right()).clamp(left_x, right_x);
                        if right_x - r_start >= 1.0 {
                            window.paint_quad(fill(
                                Bounds::new(
                                    point(px(r_start), px(sy)),
                                    size(px(right_x - r_start), px(1.0)),
                                ),
                                scan_alpha,
                            ));
                        }
                    } else if right_x - left_x >= 1.0 {
                        window.paint_quad(fill(
                            Bounds::new(
                                point(px(left_x), px(sy)),
                                size(px(right_x - left_x), px(1.0)),
                            ),
                            scan_alpha,
                        ));
                    }
                    sy += 3.0;
                }
            }

            // Solid opaque moldura mask prevents any child corner from bleeding outside the bezel curve.
            paint_solid_moldura_mask(bounds, window);

            // Crisp curved CRT perimeter outline (`screenShape`)
            let mut builder = PathBuilder::stroke(px(1.2));
            trace_crt_screen_shape(&mut builder, bounds);
            if let Ok(path) = builder.build() {
                let mut stroke_color = Hsla::from(rgb(accent));
                stroke_color.a = 0.44;
                window.paint_path(path, stroke_color);
            }
        },
    )
    .size_full()
    .into_any_element()
}

pub const POWER_ON_SECS: f32 = 1.18;

/// Horizontal position of an artifact box: a fraction of the free width or a pixel offset.
#[derive(Clone, Copy)]
enum BoxX {
    Free(f32),
    Px(f32),
}

/// One band of a CSS-like horizontal gradient: `(start, end, color, alpha)` in px from the box edge.
type Band = (f32, f32, u32, f32);

fn paint_bands(
    window: &mut Window,
    area: Bounds<Pixels>,
    box_w: f32,
    box_h: f32,
    x: BoxX,
    y_free: f32,
    bands: &[Band],
    period: f32,
) {
    let (ax, ay) = (f32::from(area.origin.x), f32::from(area.origin.y));
    let (aw, ah) = (f32::from(area.size.width), f32::from(area.size.height));
    let bx = match x {
        BoxX::Free(f) => ax + (aw - box_w) * f,
        BoxX::Px(o) => ax + o,
    };
    let by = ay + (ah - box_h) * y_free;
    let (lo, hi) = (bx.max(ax), (bx + box_w).min(ax + aw));
    let mut tile = 0.0;
    while tile < box_w {
        for &(start, end, color, alpha) in bands {
            let l = (bx + tile + start).max(lo);
            let r = (bx + tile + end).min(hi).min(bx + box_w);
            if r > l {
                window.paint_quad(fill(
                    Bounds::new(point(px(l), px(by)), size(px(r - l), px(box_h))),
                    Hsla::from(rgb(color)).opacity(alpha),
                ));
            }
        }
        if period <= 0.0 {
            break;
        }
        tile += period;
    }
}

/// Broken-pixel rows right after the CRT opens: the original CSS `matrix-crt-artifact-burst`
/// (0.4 s, 4 held steps with different band positions and opacity, no camera shake).
fn paint_memory_decode(window: &mut Window, bounds: Bounds<Pixels>, t: f32) {
    let q = (t - 0.78) / 0.40;
    let step = match q {
        q if (0.08..0.28).contains(&q) => 0,
        q if (0.28..0.48).contains(&q) => 1,
        q if (0.48..0.68).contains(&q) => 2,
        q if (0.68..0.84).contains(&q) => 3,
        _ => return,
    };
    let w = f32::from(bounds.size.width).max(1.0);
    let h = f32::from(bounds.size.height).max(1.0);
    let opacity = [0.80, 0.55, 0.75, 0.35][step];
    let fade = |a: f32| a * opacity;
    // (x px offset or free fraction, y fraction) per step for each layer.
    let l1 = [
        (BoxX::Px(0.0), 0.24),
        (BoxX::Px(-18.0), 0.31),
        (BoxX::Px(14.0), 0.18),
        (BoxX::Px(0.0), 0.65),
    ][step];
    let l2 = [(0.28, 0.62), (0.65, 0.48), (0.18, 0.74), (0.55, 0.24)][step];
    let l3 = [
        (BoxX::Px(0.0), 0.77),
        (BoxX::Px(12.0), 0.83),
        (BoxX::Px(-8.0), 0.53),
        (BoxX::Px(0.0), 0.44),
    ][step];
    let l4 = [(0.75, 0.42), (0.10, 0.68), (0.80, 0.35), (0.35, 0.81)][step];
    let scan_shift = [0.0, 3.0, -2.0, 1.0][step];

    paint_bands(
        window,
        bounds,
        w,
        7.0,
        l1.0,
        l1.1,
        &[
            (0.08 * w, 0.18 * w, 0x74f6c4, fade(0.5)),
            (0.26 * w, 0.31 * w, 0xd86eb2, fade(0.4)),
            (0.68 * w, 0.83 * w, 0xacf6e0, fade(0.45)),
        ],
        0.0,
    );
    paint_bands(
        window,
        bounds,
        w * 0.65,
        11.0,
        BoxX::Free(l2.0),
        l2.1,
        &[
            (17.0, 29.0, 0x64cde5, fade(0.4)),
            (47.0, 53.0, 0xadf1b5, fade(0.45)),
        ],
        53.0,
    );
    paint_bands(
        window,
        bounds,
        w,
        3.0,
        l3.0,
        l3.1,
        &[
            (0.16 * w, 0.28 * w, 0xdee99b, fade(0.4)),
            (0.56 * w, 0.75 * w, 0x89cff8, fade(0.45)),
        ],
        0.0,
    );
    paint_bands(
        window,
        bounds,
        w * 0.42,
        6.0,
        BoxX::Free(l4.0),
        l4.1,
        &[
            (0.0, 4.0, 0xd26da5, fade(0.35)),
            (13.0, 18.0, 0xa0f4d7, fade(0.5)),
        ],
        31.0,
    );
    let mut y = scan_shift + 11.0;
    while y < h {
        if y >= 0.0 {
            window.paint_quad(fill(
                Bounds::new(
                    point(bounds.origin.x, bounds.origin.y + px(y)),
                    size(bounds.size.width, px(1.0)),
                ),
                Hsla::from(rgb(0x99f2ca)).opacity(fade(0.08)),
            ));
        }
        y += 12.0;
    }
}

/// Paints the CRT power-on TV tube expansion, phosphor beam, and the original broken-pixel artifact burst
/// strictly inside the CRT screen bounds inside the moldura.
pub fn crt_power_on_overlay(power_elapsed_secs: Option<f32>) -> Option<AnyElement> {
    let t = power_elapsed_secs.filter(|&t| t < POWER_ON_SECS)?;
    Some(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let sx0 = f32::from(bounds.origin.x);
                let sy0 = f32::from(bounds.origin.y);
                let sw = f32::from(bounds.size.width).max(1.0);
                let sh = f32::from(bounds.size.height).max(1.0);
                let cy = sy0 + sh * 0.5;
                let cx = sx0 + sw * 0.5;
                let shutter_col = rgba(0x040709f4);

                if t < 0.78 {
                    let (h_inset_frac, v_open_frac, beam_scale_x, beam_alpha) = if t < 0.08 {
                        let u = (t / 0.08).clamp(0.0, 1.0);
                        (0.49, 0.002, 0.03 * u, 0.85 * u)
                    } else if t < 0.24 {
                        let u = ((t - 0.08) / 0.16).clamp(0.0, 1.0);
                        let ease = 1.0 - (1.0 - u).powi(2);
                        (
                            0.49 * (1.0 - ease) + 0.04 * ease,
                            0.003,
                            0.03 + 0.92 * ease,
                            0.92,
                        )
                    } else if t < 0.56 {
                        let u = ((t - 0.24) / 0.32).clamp(0.0, 1.0);
                        let ease = 1.0 - (1.0 - u).powi(3);
                        (
                            0.04 * (1.0 - ease),
                            0.003 + 0.417 * ease,
                            0.95,
                            0.85 * (1.0 - ease),
                        )
                    } else {
                        let u = ((t - 0.56) / 0.22).clamp(0.0, 1.0);
                        let ease = 1.0 - (1.0 - u).powi(2);
                        (0.0, 0.42 + 0.08 * ease, 1.0, 0.0)
                    };

                    let open_half_h = (sh * v_open_frac).max(1.5);
                    let shutter_top_h = ((cy - open_half_h) - sy0).max(0.0);
                    if shutter_top_h > 0.5 {
                        window.paint_quad(fill(
                            Bounds::new(point(px(sx0), px(sy0)), size(px(sw), px(shutter_top_h))),
                            shutter_col,
                        ));
                        let bot_y = cy + open_half_h;
                        let shutter_bot_h = (sy0 + sh - bot_y).max(0.0);
                        window.paint_quad(fill(
                            Bounds::new(point(px(sx0), px(bot_y)), size(px(sw), px(shutter_bot_h))),
                            shutter_col,
                        ));
                    }

                    let side_w = (sw * h_inset_frac).max(0.0);
                    if side_w > 0.5 {
                        window.paint_quad(fill(
                            Bounds::new(
                                point(px(sx0), px(cy - open_half_h)),
                                size(px(side_w), px(open_half_h * 2.0)),
                            ),
                            shutter_col,
                        ));
                        window.paint_quad(fill(
                            Bounds::new(
                                point(px(sx0 + sw - side_w), px(cy - open_half_h)),
                                size(px(side_w), px(open_half_h * 2.0)),
                            ),
                            shutter_col,
                        ));
                    }

                    // Bright expanding phosphor edges while tube aperture opens vertically
                    if t >= 0.24 && t < 0.72 {
                        let edge_alpha = (1.0 - ((t - 0.24) / 0.48).clamp(0.0, 1.0)) * 0.6;
                        let edge_col = Hsla::from(rgb(0xc8f7dc)).opacity(edge_alpha);
                        window.paint_quad(fill(
                            Bounds::new(
                                point(px(sx0), px(cy - open_half_h)),
                                size(px(sw), px(1.5)),
                            ),
                            edge_col,
                        ));
                        window.paint_quad(fill(
                            Bounds::new(
                                point(px(sx0), px(cy + open_half_h - 1.5)),
                                size(px(sw), px(1.5)),
                            ),
                            edge_col,
                        ));
                    }

                    // Horizontal cathode ray beam & phosphor halo in center
                    if beam_alpha > 0.01 {
                        let bw = (sw * 0.92 * beam_scale_x).max(6.0);
                        let bx = cx - bw * 0.5;
                        window.paint_quad(fill(
                            Bounds::new(point(px(bx), px(cy - 6.0)), size(px(bw), px(12.0))),
                            Hsla::from(rgb(0x8bf1b4)).opacity(beam_alpha * 0.32),
                        ));
                        window.paint_quad(fill(
                            Bounds::new(point(px(bx), px(cy - 1.5)), size(px(bw), px(3.0))),
                            Hsla::from(rgb(0xc8f7dc)).opacity(beam_alpha),
                        ));
                    }
                } else {
                    paint_memory_decode(window, bounds, t);
                }
            },
        )
        .size_full()
        .into_any_element(),
    )
}

pub fn lcd_strip_bg() -> gpui::Background {
    if !is_terminal() {
        return ink(0x0d151b).into();
    }
    linear_gradient(
        180.0,
        linear_color_stop(rgb(LCD_TOP), 0.0),
        linear_color_stop(rgb(LCD_BOTTOM), 1.0),
    )
}

/// Paints sunken calculator-LCD depth (inner shadow bezel + dot-matrix horizontal scanlines).
pub fn lcd_recess_overlay() -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let x0 = f32::from(bounds.origin.x);
            let y0 = f32::from(bounds.origin.y);
            let w = f32::from(bounds.size.width).max(1.0);
            let h = f32::from(bounds.size.height).max(1.0);

            // Subtle horizontal LCD pixel scanlines
            let line_col = rgba(0x16241816);
            let mut sy = y0 + 2.0;
            while sy < y0 + h - 2.0 {
                window.paint_quad(fill(
                    Bounds::new(
                        point(px(x0 + 1.0), px(sy)),
                        size(px((w - 2.0).max(1.0)), px(1.0)),
                    ),
                    line_col,
                ));
                sy += 3.0;
            }

            // Inner recessed bezel shadow on top, left, and right + faint bottom bevel
            window.paint_quad(fill(
                Bounds::new(point(px(x0), px(y0)), size(px(w), px(3.0))),
                rgba(0x0b140d5c),
            ));
            window.paint_quad(fill(
                Bounds::new(point(px(x0), px(y0 + 3.0)), size(px(w), px(2.0))),
                rgba(0x0b140d28),
            ));
            window.paint_quad(fill(
                Bounds::new(point(px(x0), px(y0)), size(px(3.0), px(h))),
                rgba(0x0b140d48),
            ));
            window.paint_quad(fill(
                Bounds::new(point(px(x0 + w - 3.0), px(y0)), size(px(3.0), px(h))),
                rgba(0x0b140d40),
            ));
            window.paint_quad(fill(
                Bounds::new(point(px(x0), px(y0 + h - 2.0)), size(px(w), px(2.0))),
                rgba(0xd9ebc026),
            ));
        },
    )
    .size_full()
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing of the screen is under the casing, at any size of the window.
    #[core::prelude::v1::test]
    fn the_casing_covers_no_corner_of_the_screen() {
        for (w, h) in [(780., 520.), (1280., 720.), (2560., 1400.)] {
            let at = |nx: f32, ny: f32| point(px(nx * w), px(ny * h));
            let curve = [(0.10, 0.04), (0.046667, 0.047111), (0.034667, 0.08), (0.028, 0.14)]
                .map(|(nx, ny)| crt_curve_pt(&at, nx, ny));
            for step in 0..=40 {
                let t = step as f32 / 40.;
                let weight = [(1. - t).powi(3), 3. * t * (1. - t).powi(2), 3. * t * t * (1. - t), t.powi(3)];
                let on = |of: fn(&Point<Pixels>) -> f32| -> f32 {
                    curve.iter().zip(weight).map(|(p, weight)| of(p) * weight).sum()
                };
                let (x, y) = (on(|p| f32::from(p.x)), on(|p| f32::from(p.y)));
                assert!(x <= CASING.0 || y <= CASING.1, "{w}x{h}: {x} {y}");
            }
        }
    }
}
