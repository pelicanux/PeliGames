//! The notice of a new trophy, with its tune. The same in the window and in the full screen.
use super::art::{self, HEIGHT, Look, WIDTH};
use crate::{
    state::Shell,
    widgets::typography::RETRO,
};
use gpui::{prelude::*, *};
use peligames_desktop::{
    achievement_sound,
    achievements::{Achievement, Rarity, Record},
};
use std::time::{Duration, Instant};

/// More than these at the same time are said together.
const ONE_BY_ONE: usize = 3;
const ARRIVING: f32 = 0.42;
const LEAVING: f32 = 0.24;
/// When the light goes over the trophy, and for how long.
const SHINE: (f32, f32) = (0.5, 0.7);
/// The stripes of the cartridges.
const STRIPES: [u32; 5] = [0xe2504f, 0xf2902c, 0xf6c84a, 0x2cb8a0, 0x3f7fe0];

#[derive(Clone, Copy)]
pub(super) struct Award {
    best: &'static Achievement,
    /// How many trophies it stands for.
    count: usize,
}

impl Award {
    pub fn of(achievement: &'static Achievement) -> Self {
        Self { best: achievement, count: 1 }
    }

    /// How long it stays.
    fn duration(&self) -> Duration {
        Duration::from_secs(if self.best.rarity >= Rarity::Epic { 8 } else { 6 })
    }
}

pub(super) struct Shown {
    award: Award,
    since: Instant,
    /// Takes it out of the screen in the end.
    _clock: Task<()>,
}

/// Where the notice is drawn.
pub(crate) struct Stage {
    /// Free space under it.
    pub bottom: f32,
    pub zoom: f32,
}

impl Shell {
    /// Whether somebody is looking and nothing asks for their attention.
    fn may_show_trophies(&self, window: &Window, cx: &App) -> bool {
        window.is_window_active()
            && !self.welcome.read(cx).is_open()
            && !self.appimage.read(cx).has_dialog()
            && self.launch_teleport.is_none()
    }

    fn next_trophy(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.trophies.shown.is_some()
            || self.trophies.waiting.is_empty()
            || !self.may_show_trophies(window, cx)
        {
            return;
        }
        let waiting = &mut self.trophies.waiting;
        let together = waiting.len() > ONE_BY_ONE;
        let award = if together {
            let all: Vec<_> = waiting.drain(..).map(|award| award.best).collect();
            Record::best(&all).map(|best| Award { best, count: all.len() })
        } else {
            waiting.pop_front()
        };
        let Some(award) = award else { return };
        // A test asks for the sounds without playing them.
        if self.preferences.trophy_sounds && !cfg!(test) {
            achievement_sound::play(award.best.rarity);
        }
        let duration = award.duration();
        let clock = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(duration).await;
            let _ = this.update(cx, |shell, cx| {
                shell.trophies.shown = None;
                cx.notify();
            });
        });
        self.trophies.shown = Some(Shown { award, since: Instant::now(), _clock: clock });
    }

    pub(crate) fn trophy_notice(
        &mut self,
        stage: Stage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.next_trophy(window, cx);
        let shown = self.trophies.shown.as_ref()?;
        let (award, age) = (shown.award, shown.since.elapsed().as_secs_f32());
        let left = award.duration().as_secs_f32() - age;
        let still = self.preferences.reduce_motion;
        let sparkles = award.best.rarity >= Rarity::Epic && !still;
        let whole = Bounds::new(Point::default(), window.viewport_size());
        if !still && (age < SHINE.0 + SHINE.1 || left < LEAVING + 0.1) {
            window.request_animation_frame();
        } else if sparkles {
            window.request_slow_frame(whole, cx);
        } else if !still {
            // Wakes up to leave.
            window.request_frame_after(Duration::from_secs_f32(left - LEAVING), whole, cx);
        }
        let there = if still {
            1.
        } else if left < LEAVING {
            (left / LEAVING).max(0.)
        } else {
            overshoot((age / ARRIVING).min(1.))
        };
        let zoom = stage.zoom;
        let unit = |value: f32| px((value * zoom).round());
        let rarity = award.best.rarity;
        let room = f32::from(window.viewport_size().width);
        let width = 470_f32.min(room / zoom - 32.);
        let (kicker, name, text) = if award.count > 1 {
            let many = self.trophies_text("many").replace("{count}", &award.count.to_string());
            (self.trophies_text("unlocked_many"), many, self.trophies_text("see_room"))
        } else {
            let id = award.best.id;
            let name = self.trophies_text(&format!("{id}_name"));
            let text = self.trophies_text(&format!("{id}_text"));
            (self.trophies_text("unlocked"), name, text)
        };
        let (metal, bright) = (art::glow(rarity), art::ink(rarity, false));
        let side = 2.5 * zoom;
        let trophy = div()
            .relative()
            .w(px(WIDTH as f32 * side))
            .h(px(HEIGHT as f32 * side))
            .flex_shrink_0()
            .child(
                div().absolute().top(unit(38.)).left(unit(32.)).size(px(1.)).rounded_full().shadow(
                    vec![BoxShadow {
                        color: metal.opacity(0.55),
                        offset: Point::default(),
                        blur_radius: unit(26.),
                        spread_radius: unit(16.),
                    }],
                ),
            )
            .child(art::picture(award.best, Look::Won, side))
            .when(!still, |trophy| trophy.child(lights(age, sparkles, side)));
        let card = div()
            .id("trophy-notice")
            .debug_selector(|| "trophy-notice".into())
            .occlude()
            .relative()
            .w(unit(width))
            .cursor_pointer()
            .child(frame(metal))
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(unit(16.))
                    .px(unit(20.))
                    .pt(unit(12.))
                    .pb(unit(10.))
                    .child(trophy)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(rgb(0xb4c0d6))
                            .text_size(unit(13.))
                            .line_height(unit(18.))
                            .child(
                                div()
                                    .font_family(RETRO)
                                    .text_size(unit(20.))
                                    .line_height(unit(22.))
                                    .text_color(bright)
                                    .child(kicker),
                            )
                            .child(
                                div()
                                    .text_size(unit(20.))
                                    .line_height(unit(27.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(white())
                                    .truncate()
                                    .child(name),
                            )
                            .child(div().line_clamp(2).child(text))
                            .child(
                                div()
                                    .mt(unit(3.))
                                    .text_size(unit(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(bright)
                                    .child(self.trophies_text(room_key(rarity))),
                            ),
                    ),
            )
            .on_click(cx.listener(|shell, _, window, cx| shell.open_trophies(window, cx)));
        Some(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(stage.bottom + 22. * zoom - (1. - there) * 150. * zoom))
                .flex()
                .justify_center()
                .opacity(there.clamp(0., 1.))
                .font_family(crate::widgets::typography::BODY)
                .child(card)
                .into_any_element(),
        )
    }

    /// The free space at the bottom of the window.
    pub(crate) fn trophy_stage(&self, visiting: bool) -> Stage {
        use peligames_desktop::dock::Position;
        let dock = !visiting && self.dock_position() == Position::Bottom;
        let bottom = if dock { crate::screens::dock::BOTTOM_DOCK_ITEM_HEIGHT + 24. } else { 0. };
        Stage { bottom, zoom: self.preferences.scale }
    }
}

/// Goes a little past the end and comes back.
fn overshoot(t: f32) -> f32 {
    let back = t - 1.;
    1. + 2.2 * back.powi(3) + 1.2 * back.powi(2)
}

pub(super) fn room_key(rarity: Rarity) -> &'static str {
    ["common", "rare", "epic", "legendary"][rarity as usize]
}

/// A dark card with the corners of the old screens, and the stripes of the cartridges on top.
fn frame(metal: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let step = (bounds.size.height / 34.).round().max(px(2.));
            let mut ink = |inset: Edges<Pixels>, color: Hsla| {
                let place = Bounds::from_corners(
                    bounds.origin + point(inset.left, inset.top),
                    bounds.bottom_right() - point(inset.right, inset.bottom),
                );
                window.paint_quad(fill(place, color));
            };
            let edges = |x: Pixels, y: Pixels| Edges { left: x, right: x, top: y, bottom: y };
            let outline = Hsla::from(rgb(0x070910));
            ink(edges(px(0.), step), outline);
            ink(edges(step, px(0.)), outline);
            ink(edges(step, step), rgb(0x161c30).into());
            let band = bounds.size.height - step * 2.5;
            ink(Edges { bottom: band, ..edges(step, step) }, metal);
            let stripe = bounds.size.width * 0.045;
            for (index, color) in STRIPES.iter().rev().enumerate() {
                let right = step + stripe * index as f32;
                let left = bounds.size.width - right - stripe;
                ink(Edges { left, right, top: step, bottom: band }, rgb(*color).into());
            }
        },
    )
    .absolute()
    .inset_0()
}

/// A light that crosses the trophy when it arrives and, for the rarest, stars around it.
fn lights(age: f32, sparkles: bool, side: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            if sparkles {
                for (index, (x, y)) in
                    [(1., 9.), (24., 6.), (26., 18.), (-1., 20.), (20., 1.)].into_iter().enumerate()
                {
                    let light = ((age * 2.6 + index as f32 * 1.3).sin()).max(0.);
                    let center = bounds.origin + point(px(x * side), px(y * side));
                    art::sparkle(center, px(side), white().opacity(light), window);
                }
            }
            let (start, length) = SHINE;
            let gone = (age - start) / length;
            if (0. ..1.).contains(&gone) {
                let left = bounds.left() + bounds.size.width * (gone * 1.4 - 0.2);
                let light = white().opacity(0.28 * (gone * std::f32::consts::PI).sin());
                let place = Bounds::new(
                    point(left, bounds.top() + px(4. * side)),
                    size(px(3. * side), px(20. * side)),
                );
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    window.paint_quad(fill(place, light));
                });
            }
        },
    )
    .absolute()
    .inset_0()
}
