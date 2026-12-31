//! The looks that move. New points are sent to the images that are already on the screen, and the
//! window is neither laid out nor painted again for them. See `Window::update_image`.
use crate::widgets::palette;
use gpui::{prelude::*, *};
use peligames_desktop::matrix::chat::Frame;
use peligames_scene::member_art::{self, FRAME_REACH, Motion};
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

const STEP: Duration = Duration::from_millis(50);
/// How often the window is painted, which tells what is still in sight.
const CHECK: Duration = Duration::from_secs(1);
/// What was not painted for this long is not in sight anymore.
const FORGET: Duration = Duration::from_secs(3);
/// Where it stands still, without the effects.
const STILL: f64 = 1.3;
/// The sides of a backdrop go in steps, for a panel that is being stretched not to need an image
/// for each width.
const STRETCH: f32 = 16.;
/// A larger backdrop is drawn with fewer points.
const MOST_POINTS: f32 = 36_000.;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Drawing {
    Frame { motion: Motion, side: u32 },
    Backdrop { motion: Motion, size: (u32, u32), focus: u32 },
}

impl Drawing {
    fn size(self) -> (u32, u32) {
        match self {
            Self::Frame { side, .. } => (side, side),
            Self::Backdrop { size, .. } => size,
        }
    }

    fn pixels(self, seconds: f64) -> Vec<u8> {
        match self {
            Self::Frame { motion, side } => member_art::frame(motion, side, seconds),
            Self::Backdrop { motion, size, focus } => {
                member_art::backdrop(motion, size, focus as f32, seconds)
            }
        }
    }
}

struct Shown {
    image: Arc<RenderImage>,
    painted: Instant,
}

/// What is in sight in one window. People with the same look share the image.
#[derive(Default)]
struct Sight {
    drawings: HashMap<Drawing, Shown>,
    moving: bool,
}

thread_local! {
    static SIGHTS: RefCell<HashMap<WindowId, Sight>> = Default::default();
}

fn seconds() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

pub(super) fn of_frame(frame: Frame) -> Option<Motion> {
    match frame {
        Frame::Orbit => Some(Motion::Orbit),
        Frame::BlackHole => Some(Motion::BlackHole),
        Frame::Psychedelic => Some(Motion::Psychedelic),
        Frame::Aura => Some(Motion::Aura),
        Frame::None | Frame::Ring | Frame::Coin | Frame::Neon | Frame::Pixel => None,
    }
}

/// What goes over a picture of `side`, past its edges.
pub(super) fn frame(motion: Motion, side: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let side = (f32::from(bounds.size.width) * window.scale_factor()).round() as u32;
            paint(Drawing::Frame { motion, side }, bounds, window, cx);
        },
    )
    .absolute()
    .inset(px(-side * (FRAME_REACH - 1.) / 2.))
}

/// Fills `bounds`, with its subject at `focus` from the left.
pub(super) fn backdrop(
    motion: Motion,
    bounds: Bounds<Pixels>,
    focus: f32,
    window: &mut Window,
    cx: &mut App,
) {
    let [width, height] = [bounds.size.width, bounds.size.height].map(f32::from);
    if width < 1. || height < 1. {
        return;
    }
    let scale = window.scale_factor().min((MOST_POINTS / (width * height)).sqrt());
    let points = |side: f32, step: f32| ((side / step).ceil() * step * scale).round() as u32;
    let size = (points(width, STRETCH), points(height, 4.));
    let focus = (focus / width * size.0 as f32 / 4.).round() as u32 * 4;
    paint(Drawing::Backdrop { motion, size, focus }, bounds, window, cx);
}

fn paint(drawing: Drawing, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    if !window.content_mask().bounds.intersects(&bounds) {
        return;
    }
    let still = palette(cx).performance;
    let id = window.window_handle().window_id();
    let image = SIGHTS.with_borrow_mut(|sights| {
        let shown = sights.entry(id).or_default().drawings.entry(drawing).or_insert_with(|| {
            let (width, height) = drawing.size();
            let pixels = drawing.pixels(if still { STILL } else { seconds() });
            let pixels = image::RgbaImage::from_raw(width, height, pixels).unwrap_or_default();
            let image = Arc::new(RenderImage::new([image::Frame::new(pixels)]));
            Shown { image, painted: Instant::now() }
        });
        shown.painted = Instant::now();
        shown.image.clone()
    });
    if let Err(error) = window.paint_image(bounds, Corners::default(), image, 0, false) {
        eprintln!("Look of a member: {error}");
    }
    if !still {
        window.request_frame_after(CHECK, bounds, cx);
        start(id, window, cx);
    }
}

/// Moves what is in sight, once for each window, until nothing is or the window is not in use.
fn start(id: WindowId, window: &mut Window, cx: &mut App) {
    let moving = SIGHTS.with_borrow_mut(|sights| {
        sights.get_mut(&id).is_none_or(|sight| std::mem::replace(&mut sight.moving, true))
    });
    if moving {
        return;
    }
    window
        .spawn(cx, async move |cx| {
            loop {
                cx.background_executor().timer(STEP).await;
                match cx.update(|window, cx| advance(id, window, cx)) {
                    Ok(true) => {}
                    Ok(false) => break,
                    // The window is gone.
                    Err(_) => {
                        SIGHTS.with_borrow_mut(|sights| sights.remove(&id));
                        break;
                    }
                }
            }
        })
        .detach();
}

/// Whether there is still something to move.
fn advance(id: WindowId, window: &mut Window, cx: &mut App) -> bool {
    SIGHTS.with_borrow_mut(|sights| {
        let Some(sight) = sights.get_mut(&id) else {
            return false;
        };
        // Being in use again paints the window, which starts this again.
        sight.moving = window.is_window_active() && !palette(cx).performance;
        if !sight.moving {
            return false;
        }
        let now = seconds();
        sight.drawings.retain(|drawing, shown| {
            let in_sight = shown.painted.elapsed() < FORGET;
            if in_sight {
                window.update_image(&shown.image, 0, &drawing.pixels(now));
            } else {
                let _ = window.drop_image(shown.image.clone());
            }
            in_sight
        });
        sight.moving = !sight.drawings.is_empty();
        sight.moving
    })
}
