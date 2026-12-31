//! What is behind the card of a member. Everything is drawn here, for the size of the card.
use super::{moving, of};
use gpui::{prelude::*, *};
use peligames_desktop::matrix::chat::Backdrop;
use peligames_scene::member_art::Motion;

/// The drawing, inside `corners`, to be the first child of the card.
pub fn backdrop(backdrop: Backdrop, corners: Corners<Pixels>) -> Option<Div> {
    backdrop_beside(backdrop, corners, None)
}

/// The same, with its moon or sun before what `taken` of its end has over it.
pub fn backdrop_beside(
    backdrop: Backdrop,
    corners: Corners<Pixels>,
    taken: Option<Pixels>,
) -> Option<Div> {
    let rounded = div()
        .rounded_tl(corners.top_left)
        .rounded_tr(corners.top_right)
        .rounded_bl(corners.bottom_left)
        .rounded_br(corners.bottom_right)
        .clip_corners();
    let drawing = drawing(backdrop, taken)?;
    Some(rounded.absolute().inset_0().child(drawing.size_full()))
}

fn drawing(backdrop: Backdrop, taken: Option<Pixels>) -> Option<gpui::Canvas<()>> {
    let paint: fn(&mut Canvas, &mut App) = match backdrop {
        Backdrop::None => return None,
        Backdrop::Night => |canvas, _| night(canvas),
        Backdrop::Arcade => |canvas, _| arcade(canvas),
        Backdrop::Tube => |canvas, _| tube(canvas),
        Backdrop::Valley => |canvas, _| valley(canvas),
        Backdrop::Orbit => |canvas, cx| moves(canvas, Motion::Orbit, cx),
        Backdrop::BlackHole => |canvas, cx| moves(canvas, Motion::BlackHole, cx),
        Backdrop::Psychedelic => |canvas, cx| moves(canvas, Motion::Psychedelic, cx),
        Backdrop::Aura => |canvas, cx| moves(canvas, Motion::Aura, cx),
    };
    Some(canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            // The corners only cut what is round.
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                paint(&mut Canvas { bounds, taken, window }, cx);
                // The name is always read.
                let shade = |alpha: f32| black().opacity(alpha);
                window.paint_quad(fill(bounds, gradient(90., shade(0.38), shade(0.))));
            });
        },
    ))
}

fn gradient(angle: f32, from: Hsla, to: Hsla) -> Background {
    linear_gradient(angle, linear_color_stop(from, 0.), linear_color_stop(to, 1.))
}

struct Canvas<'a> {
    bounds: Bounds<Pixels>,
    taken: Option<Pixels>,
    window: &'a mut Window,
}

impl Canvas<'_> {
    fn size(&self) -> (f32, f32) {
        (f32::from(self.bounds.size.width), f32::from(self.bounds.size.height))
    }

    fn fill(&mut self, angle: f32, from: u32, to: u32) {
        self.window.paint_quad(fill(self.bounds, gradient(angle, of(from), of(to))));
    }

    fn area(&self, x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(self.bounds.origin + point(px(x), px(y)), size(px(width), px(height)))
    }

    fn rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: Hsla) {
        let area = self.area(x, y, width, height);
        self.window.paint_quad(fill(area, color));
    }

    /// A line that is only seen away from the texts, which are on the left.
    fn line(&mut self, y: f32, color: Hsla) {
        let area = self.area(0., y, self.size().0, 1.);
        let from = linear_color_stop(color.opacity(0.), 0.25);
        self.window
            .paint_quad(fill(area, linear_gradient(90., from, linear_color_stop(color, 0.7))));
    }

    /// Where the moon and the sun are: before the button that ends the wide cards.
    fn sky(&self) -> f32 {
        let (width, height) = self.size();
        if let Some(taken) = self.taken {
            return width - f32::from(taken) - height * 0.5;
        }
        width - height * if width > height * 5.5 { 1.45 } else { 0.55 }
    }

    fn circle(&mut self, x: f32, y: f32, radius: f32, color: impl Into<Background>) {
        let area = self.area(x - radius, y - radius, radius * 2., radius * 2.);
        self.window.paint_quad(fill(area, color).corner_radii(px(radius)));
    }
}

fn moves(canvas: &mut Canvas, motion: Motion, cx: &mut App) {
    let focus = canvas.sky();
    moving::backdrop(motion, canvas.bounds, focus, canvas.window, cx);
}

/// Stars and a moon.
fn night(canvas: &mut Canvas) {
    canvas.fill(100., 0x141a33, 0x33307a);
    let (width, height) = canvas.size();
    for index in 0..26 {
        // Spread without a pattern that is seen, and always the same.
        let at = |step: f32| (index as f32 * step + 0.13).fract();
        let side = if index % 5 == 0 { 2. } else { 1. };
        let alpha = 0.35 + 0.6 * at(0.37);
        canvas.rect(at(0.618) * width, at(0.414) * height, side, side, white().opacity(alpha));
    }
    let radius = height * 0.2;
    let (x, y) = (canvas.sky(), height * 0.42);
    canvas.circle(x, y, radius * 1.5, of(0xf5e9b8).opacity(0.1));
    canvas.circle(x, y, radius, of(0xf5e9b8));
    canvas.circle(x - radius * 0.45, y - radius * 0.2, radius * 0.86, of(0x2c2a69));
}

/// The sun of the arcades over a floor of lines.
fn arcade(canvas: &mut Canvas) {
    canvas.fill(100., 0x1c1030, 0x5a1767);
    let (width, height) = canvas.size();
    let floor = height * 0.62;
    let (x, radius) = (canvas.sky(), height * 0.44);
    canvas.circle(x, floor, radius, gradient(180., of(0xffd76b), of(0xff3f9f)));
    for cut in 0..3 {
        let y = floor - radius * (0.12 + 0.2 * cut as f32);
        canvas.rect(x - radius, y, radius * 2., 1.5, of(0x471458));
    }
    canvas.rect(0., floor, width, height - floor, of(0x1a0b2e));
    canvas.line(floor, of(0xff6bd6));
    let mut y = floor;
    let mut step = height * 0.05;
    while y < height {
        canvas.line(y, of(0xff3fc7).opacity(0.45));
        y += step;
        step *= 1.45;
    }
    // Each line leaves the horizon and opens towards the bottom, in small steps.
    let rows = 8;
    let row = (height - floor) / rows as f32;
    for line in -14..=14 {
        for index in 0..rows {
            let spread = height * (0.12 + 0.05 * index as f32);
            let left = x + line as f32 * spread;
            if left > width * 0.45 {
                let color = of(0x36d6ff).opacity(0.3);
                canvas.rect(left, floor + index as f32 * row, 1., row, color);
            }
        }
    }
}

/// The green glass of an old television.
fn tube(canvas: &mut Canvas) {
    canvas.fill(160., 0x1f5a43, 0x0a1c16);
    let (width, height) = canvas.size();
    // The glow of the glass, from both sides of its brightest point.
    let (glow, half) = (of(0x59f0ac), width * 0.3);
    for (x, from, to) in [(width - half * 2., 0., 0.24), (width - half, 0.24, 0.)] {
        let area = canvas.area(x, 0., half, height);
        let colors = gradient(90., glow.opacity(from), glow.opacity(to));
        canvas.window.paint_quad(fill(area, colors));
    }
    canvas.rect(0., height * 0.3, width, height * 0.12, of(0x9dffd2).opacity(0.1));
    let mut y = 0.;
    while y < height {
        canvas.rect(0., y, width, 1.5, black().opacity(0.3));
        y += 4.;
    }
}

/// A valley of blocks in a clear day.
fn valley(canvas: &mut Canvas) {
    canvas.fill(180., 0x2a6fb0, 0x5fb3cf);
    let (width, height) = canvas.size();
    let block = (height / 16.).max(3.).round();
    let blocks = |x: f32, y: f32, width: f32, height: f32| {
        [x * block, y * block, width * block, height * block]
    };
    let count = (width / block).ceil() as i32;
    let rows = (height / block).ceil() as i32;
    let sun = (canvas.sky() / block).round() - 2.;
    let mut paint = |[x, y, width, height]: [f32; 4], color: u32| {
        canvas.rect(x, y, width, height, of(color));
    };
    paint(blocks(sun, 2., 3., 3.), 0xffe08a);
    for (x, y) in [(0.42, 3.), (0.66, 5.)] {
        let x = (count as f32 * x).round();
        paint(blocks(x, y, 6., 1.), 0xe8f6fb);
        paint(blocks(x + 1., y - 1., 3., 1.), 0xe8f6fb);
    }
    for column in 0..count {
        let wave = |step: f32, high: f32| ((column as f32 * step).sin() * high).round();
        let far = 5. + wave(0.21, 1.6) + wave(0.09, 1.4);
        paint(blocks(column as f32, rows as f32 - far, 1., far), 0x3f8f7a);
        let near = 3. + wave(0.13, 1.2);
        let top = rows as f32 - near;
        paint(blocks(column as f32, top, 1., 1.), 0x7cc04b);
        paint(blocks(column as f32, top + 1., 1., near), 0x6b4526);
    }
}
