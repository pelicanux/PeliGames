//! What is drawn over the cover. Everything comes from the time, so nothing is kept between frames.
use super::{stages::ANSWERS, *};

pub(super) const NIGHT: u32 = 0x0b0f18;
/// Between the bar and the edges of the cover.
pub(super) const MARGIN: f32 = 14.;
pub(super) const BAR: f32 = 7.;
const GAP: f32 = 4.;
const COLUMNS: usize = 14;
const ROWS: usize = 21;
const EMBERS: usize = 26;
const BANDS: usize = 14;

pub(super) fn soft(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

/// Always the same number, from 0 to 1, for the same `seed`.
fn chance(seed: usize) -> f32 {
    let wave = (seed as f32 * 12.9898 + 4.1).sin() * 43_758.547;
    wave - wave.floor()
}

/// The picture comes closer and goes back, a little aside, as if the camera floated.
pub(super) fn plane(bounds: Bounds<Pixels>, seconds: f32) -> Bounds<Pixels> {
    let zoom = 1.05 + 0.03 * (seconds * 0.35).sin();
    let area = size(bounds.size.width * zoom, bounds.size.height * zoom);
    let drift = point(
        bounds.size.width * 0.007 * (seconds * 0.27).sin(),
        bounds.size.height * 0.007 * (seconds * 0.21).cos(),
    );
    let corner = bounds.center() - point(area.width / 2., area.height / 2.) + drift;
    Bounds::new(corner, area)
}

/// Pixels that wait in waves and, once there is a picture, burst from the bottom up. `shown` is
/// how much of it is seen.
pub(super) fn grid(
    bounds: Bounds<Pixels>,
    seconds: f32,
    shown: f32,
    accent: Hsla,
    window: &mut Window,
) {
    if shown >= 1. {
        return;
    }
    let cell = size(bounds.size.width / COLUMNS as f32, bounds.size.height / ROWS as f32);
    for index in 0..COLUMNS * ROWS {
        let (column, row) = ((index % COLUMNS) as f32, (index / COLUMNS) as f32);
        let (x, y) = (column / (COLUMNS - 1) as f32, row / (ROWS - 1) as f32);
        // The turn of each one: mostly its height, and some of it by chance.
        let turn = 0.62 * ((1. - y) * 0.75 + x * 0.25) + 0.13 * chance(index);
        let gone = ((shown - turn) / 0.25).clamp(0., 1.);
        if gone >= 1. {
            continue;
        }
        let far = ((x - 0.5).powi(2) + ((y - 0.5) * 1.5).powi(2)).sqrt();
        let wave = (far * 9. - seconds * 1.9).cos().max(0.).powi(5) * (0.6 + 0.4 * chance(index));
        let whole = 1. - soft(gone);
        let area = size(cell.width * whole, cell.height * whole);
        let center = bounds.origin + point(cell.width * (column + 0.5), cell.height * (row + 0.5));
        let tile = Bounds::new(center - point(area.width / 2., area.height / 2.), area);
        if gone <= 0. {
            window.paint_quad(fill(tile, rgb(NIGHT)));
            let inside = tile.inset(px(1.5));
            window.paint_quad(fill(inside, white().opacity(0.022)).corner_radii(px(2.)));
            window.paint_quad(fill(inside, accent.opacity(0.2 * wave)).corner_radii(px(2.)));
        } else {
            let flash = accent.blend(white().opacity(0.75 * (1. - gone)));
            window.paint_quad(fill(tile, flash.opacity(1. - gone * 0.6)).corner_radii(px(2.)));
        }
    }
}

/// Small lights that rise and vanish.
pub(super) fn embers(
    bounds: Bounds<Pixels>,
    seconds: f32,
    shown: f32,
    accent: Hsla,
    window: &mut Window,
) {
    for index in 0..EMBERS {
        let (place, pace, kind) = (chance(index), chance(index + 90), chance(index + 180));
        let life = (seconds * (0.05 + 0.07 * pace) + chance(index + 270)).fract();
        let sway = (seconds * (0.5 + pace) + kind * 6.).sin() * 0.03;
        let center = bounds.origin
            + point(
                bounds.size.width * (place + sway),
                bounds.size.height * (1.02 - life * (0.55 + 0.45 * kind)),
            );
        let alive = (life * std::f32::consts::PI).sin() * shown;
        let color = if kind > 0.55 { accent } else { rgb(0xffc27a).into() };
        let side = 1.6 + 2.2 * pace;
        for (grown, strength) in [(3.2, 0.12), (1., 0.85)] {
            let side = px(side * grown);
            let spot = Bounds::new(center - point(side / 2., side / 2.), size(side, side));
            let light = fill(spot, color.opacity(alive * strength));
            window.paint_quad(light.corner_radii(side / 2.));
        }
    }
}

/// A leaning light that crosses the picture.
pub(super) fn sweep(bounds: Bounds<Pixels>, t: f32, window: &mut Window) {
    let (width, height) = (bounds.size.width, bounds.size.height);
    let lean = width * 0.45;
    let strength = (t * std::f32::consts::PI).sin();
    for step in 1..=BANDS {
        // Thin layers, one inside the other, for the light to have no edge.
        let band = width * 0.55 * (step as f32 / BANDS as f32).powi(2);
        let start = bounds.left() - lean - band / 2. + (width + lean * 2.) * soft(t) - lean / 2.;
        let mut path = PathBuilder::fill();
        path.move_to(point(start + lean, bounds.top()));
        path.line_to(point(start + lean + band, bounds.top()));
        path.line_to(point(start + band, bounds.top() + height));
        path.line_to(point(start, bounds.top() + height));
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, white().opacity(0.035 * strength));
        }
    }
}

/// The dark where the bar and its words are read.
pub(super) fn shade(bounds: Bounds<Pixels>, window: &mut Window) {
    let height = (bounds.size.height * 0.34).min(px(130.));
    let corner = point(bounds.left(), bounds.bottom() - height);
    let area = Bounds::new(corner, size(bounds.size.width, height));
    let night = Hsla::from(rgb(0x05070c));
    window.paint_quad(fill(
        area,
        linear_gradient(
            180.,
            linear_color_stop(night.opacity(0.), 0.),
            linear_color_stop(night.opacity(0.92), 1.),
        ),
    ));
}

/// One part for each answer. The last one is filled as `charge` goes, and the next one waits lit.
pub(super) fn bar(
    bounds: Bounds<Pixels>,
    answered: usize,
    charge: f32,
    busy: bool,
    seconds: f32,
    accent: Hsla,
    window: &mut Window,
) {
    let whole = f32::from(bounds.size.width) - MARGIN * 2.;
    let width = (whole - GAP * (ANSWERS - 1) as f32) / ANSWERS as f32;
    let top = bounds.bottom() - px(MARGIN + BAR);
    let round = px(BAR / 2.);
    for index in 0..ANSWERS {
        let left = bounds.left() + px(MARGIN + index as f32 * (width + GAP));
        let part = |width: f32| Bounds::new(point(left, top), size(px(width), px(BAR)));
        let waiting = index == answered;
        let pulse = 0.5 - 0.5 * (seconds * 3.2).cos();
        let empty =
            if waiting { accent.opacity(0.18 + 0.2 * pulse) } else { white().opacity(0.14) };
        window.paint_quad(fill(part(width), empty).corner_radii(round));
        if index >= answered {
            continue;
        }
        let filling = if index + 1 == answered { soft(charge) } else { 1. };
        let filled = part((width * filling).max(BAR));
        window.paint_shadows(
            filled,
            Corners::all(round),
            &[BoxShadow {
                color: accent.opacity(0.75),
                offset: point(px(0.), px(0.)),
                blur_radius: px(9.),
                spread_radius: px(0.),
            }],
        );
        window.paint_quad(fill(filled, accent).corner_radii(round));
        let mut shine = filled;
        shine.size.height = px(BAR * 0.4);
        window.paint_quad(fill(shine, white().opacity(0.3)).corner_radii(round));
        if busy {
            // A light that runs through the whole bar while the installer works.
            let at = (seconds * 0.7).fract() * (ANSWERS + 1) as f32 - 0.5;
            let near = (1. - (at - index as f32 - 0.5).abs()).max(0.);
            window.paint_quad(fill(filled, white().opacity(0.6 * near)).corner_radii(round));
        }
    }
}
