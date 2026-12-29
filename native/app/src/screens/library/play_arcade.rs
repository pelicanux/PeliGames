//! A decorative arcade flight on the upper edge of the launch button.
use gpui::{prelude::*, *};
use std::{cell::Cell, time::Instant};

const EXIT_SECONDS: f32 = 0.18;
const FIRST_ASTEROID_SECONDS: f32 = 0.48;
const ASTEROID_PERIOD: f32 = 1.22;
const ARCADE_SELECTOR: &str = "details-preparation-arcade";

#[derive(Clone, Copy)]
enum Flight {
    Preparing(Instant),
    Exiting { started: Instant, at: f32 },
}

#[derive(Default)]
pub(super) struct Arcade(Cell<Option<Flight>>);

impl Arcade {
    pub(super) fn layer(
        &self,
        preparing: bool,
        running: bool,
        reduced_motion: bool,
        edge: Hsla,
    ) -> Option<AnyElement> {
        let now = Instant::now();
        let flight = match (reduced_motion, preparing, running, self.0.get()) {
            (true, _, _, _) => None,
            (false, true, _, Some(flight @ Flight::Preparing(_))) => Some(flight),
            (false, true, _, _) => Some(Flight::Preparing(now)),
            (false, false, true, Some(Flight::Preparing(started))) => Some(Flight::Exiting {
                started: now,
                at: now.duration_since(started).as_secs_f32(),
            }),
            (false, false, true, Some(flight @ Flight::Exiting { started, .. }))
                if now.duration_since(started).as_secs_f32() < EXIT_SECONDS =>
            {
                Some(flight)
            }
            _ => None,
        };
        self.0.set(flight);
        let flight = flight?;

        Some(
            div()
                .id(ARCADE_SELECTOR)
                .debug_selector(|| ARCADE_SELECTOR.into())
                .absolute()
                .inset_0()
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            let (seconds, exit) = match flight {
                                Flight::Preparing(started) => (started.elapsed().as_secs_f32(), 0.),
                                Flight::Exiting { started, at } => {
                                    (at, (started.elapsed().as_secs_f32() / EXIT_SECONDS).min(1.))
                                }
                            };
                            paint_flight(window, bounds, seconds, exit, edge);
                            if window.is_window_active() && exit < 1. {
                                window.request_animation_frame();
                            }
                        },
                    )
                    .size_full(),
                )
                .into_any_element(),
        )
    }
}

fn paint_flight(window: &mut Window, bounds: Bounds<Pixels>, seconds: f32, exit: f32, edge: Hsla) {
    let left = bounds.left() + px(13.);
    let right = bounds.right() - px(13.);
    let top = bounds.top() + px(3.);
    if left >= right {
        return;
    }

    let lane = Bounds::from_corners(point(left, top), point(right, top + px(15.)));
    let x = |fraction| left + lane.size.width * fraction;
    let arrival = (seconds / 0.43).min(1.);
    let ship = -0.07 + 0.35 * (1. - (1. - arrival).powi(2));
    let asteroid = 1.06 - (seconds - FIRST_ASTEROID_SECONDS).rem_euclid(ASTEROID_PERIOD);
    let passed_arrival = seconds >= FIRST_ASTEROID_SECONDS;
    let dodge = if passed_arrival {
        (1. - ((asteroid - ship) / 0.16).abs()).clamp(0., 1.)
    } else {
        0.
    };
    let height = top + px(2. + 7. * dodge);
    let ship = x(ship + (1.12 - ship) * exit.powi(2));
    let light = white().blend(edge.opacity(0.21));
    let shadow = Hsla::from(rgb(0x29190d));
    let ember = Hsla::from(rgb(0xffa827));

    window.with_content_mask(Some(ContentMask { bounds: lane }), |window| {
        if passed_arrival {
            let rock = point(x(asteroid), top + px(1.));
            let opacity = 1. - exit;
            for (dx, dy, width, height) in [(1., 0., 4., 1.), (0., 1., 6., 4.), (2., 5., 3., 1.)] {
                pixel_rect(window, rock, dx, dy, width, height, shadow.opacity(opacity));
            }
            pixel_rect(window, rock, 1., 1., 3., 2., light.opacity(0.77 * opacity));
            pixel_rect(window, rock, 4., 3., 1., 1., ember.opacity(opacity));
        }
        if (0.13..0.49).contains(&seconds) {
            let shot = point(x(0.11 + (seconds - 0.13) * 2.6), top + px(5.));
            pixel_rect(window, shot, 0., 0., 10., 3., shadow.opacity(1. - exit));
            pixel_rect(window, shot, 2., 1., 7., 1., light.opacity(1. - exit));
        }
        let nose = point(ship, height);
        let flame = 2. + (seconds * 18.).sin().max(0.) * 4.;
        pixel_rect(window, nose, -flame, 2., flame, 3., ember);
        // Horizontal spans form the silhouette of the ship.
        for (dy, inset, width) in [
            (0., 0., 4.),
            (1., 1., 6.),
            (2., 2., 8.),
            (3., 2., 8.),
            (4., 1., 6.),
            (5., 0., 4.),
        ] {
            pixel_rect(window, nose, 0., dy, width + 2., 1., shadow);
            pixel_rect(window, nose, 1. + inset, dy, width - inset, 1., light);
        }
        pixel_rect(window, nose, 4., 2., 2., 2., ember);
    });
}

fn pixel_rect(
    window: &mut Window,
    origin: Point<Pixels>,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    color: Hsla,
) {
    window.paint_quad(fill(
        Bounds::new(origin + point(px(x), px(y)), size(px(width), px(height))),
        color,
    ));
}
