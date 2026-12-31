//! The stages of the form, which light up one after the other as the person fills them.
//! Only the one that has just lit is animated; a still form asks for no frame.
use super::{cover_paint::soft, *};
use crate::widgets::{icons::icon_colored, selection::anchor_tracker};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

/// A spark comes from the previous stage, and then this one turns on like a screen.
const LIGHTING: Duration = Duration::from_millis(720);
const SPARK_ENDS: f32 = 0.42;
const SCREEN_STARTS: f32 = 0.3;
/// Between stages that light together.
const BEHIND: Duration = Duration::from_millis(170);
/// How much is seen of what still waits.
const ASLEEP: f32 = 0.36;
const COUNT: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    Action,
    Program,
    Name,
    Location,
    Proton,
    Shortcuts,
    Actions,
}

/// What to do, the program, its name, its folder and its Proton.
pub(in crate::screens) const ANSWERS: usize = 5;

#[derive(Default)]
pub(super) struct Journey {
    lit: [Option<Instant>; COUNT],
    /// Where each stage is, for the spark.
    places: [Rc<Cell<Bounds<Pixels>>>; COUNT],
}

fn part(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0., 1.)
}

impl Journey {
    pub fn answer(&mut self, answered: usize, still: bool) {
        let now = Instant::now();
        let mut before: Option<Instant> = None;
        for (index, lit) in self.lit.iter_mut().enumerate() {
            // The shortcuts are optional, so the actions do not wait for them.
            if index.min(ANSWERS) > answered {
                *lit = None;
            } else if lit.is_none() {
                let start = before.map_or(now, |before| now.max(before + BEHIND));
                *lit =
                    Some(if still { now.checked_sub(LIGHTING * 2).unwrap_or(now) } else { start });
            }
            before = *lit;
        }
    }

    fn is_open(&self, stage: Stage) -> bool {
        self.lit[stage as usize].is_some()
    }

    /// From 0, asleep, to 1.
    fn light(&self, index: usize) -> f32 {
        self.lit[index]
            .map_or(0., |lit| (lit.elapsed().as_secs_f32() / LIGHTING.as_secs_f32()).min(1.))
    }

    pub fn is_moving(&self) -> bool {
        (0..COUNT).any(|index| self.lit[index].is_some() && self.light(index) < 1.)
    }

    /// The spark that goes from a stage to the next one, over all of them.
    fn spark(&self, accent: Hsla) -> Option<AnyElement> {
        let sparks: Vec<_> = (1..COUNT)
            .filter_map(|index| {
                let t = part(self.light(index), 0., SPARK_ENDS);
                let places = [self.places[index - 1].clone(), self.places[index].clone()];
                (t > 0. && t < 1.).then_some((t, places))
            })
            .collect();
        if sparks.is_empty() {
            return None;
        }
        let trail = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                for (t, places) in &sparks {
                    let [from, to] = places.each_ref().map(|place| place.get().center());
                    for step in 0..9 {
                        let at = soft((t - step as f32 * 0.035).max(0.));
                        let side = px(6. - step as f32 * 0.5);
                        let place = from + (to - from) * at - point(side / 2., side / 2.);
                        let color = if step == 0 {
                            white()
                        } else {
                            accent.opacity(0.8 - step as f32 * 0.09)
                        };
                        window.paint_quad(fill(Bounds::new(place, size(side, side)), color));
                    }
                }
            },
        );
        Some(trail.absolute().inset_0().into_any_element())
    }

    /// A line opens in the middle and fills the stage, like an old television being turned on.
    fn screen(&self, stage: Stage, radius: f32, accent: Hsla) -> Option<AnyElement> {
        let light = self.light(stage as usize);
        if light >= 1. || light <= SCREEN_STARTS {
            return None;
        }
        let t = part(light, SCREEN_STARTS, 1.);
        let (wide, tall) = (soft(part(t, 0., 0.4)), soft(part(t, 0.3, 1.)));
        let glow = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let area = |width: Pixels, height: Pixels| {
                    let corner = bounds.center() - point(width / 2., height / 2.);
                    Bounds::new(corner, size(width, height))
                };
                let width = bounds.size.width * wide;
                let screen = area(width, (bounds.size.height * tall).max(px(2.)));
                let round = px(radius).min(screen.size.height / 2.);
                let light = fill(screen, accent.opacity(0.34 * (1. - tall))).corner_radii(round);
                window.paint_quad(light);
                let line = area(width * (1. - tall * 0.4), px(2.));
                window.paint_quad(fill(line, white().opacity(0.85 * (1. - tall))));
            },
        );
        Some(glow.absolute().inset_0().into_any_element())
    }
}

impl Shell {
    /// How many of the answers are there, in their order.
    pub(in crate::screens) fn installation_answers(&self, cx: &App) -> usize {
        let action = self.installation_layout.action;
        let path = self.game_path.read(cx).content.trim();
        [
            action.is_some(),
            action.is_some_and(|action| self.installation_program.is_ready(path, action)),
            !self.game_name.read(cx).content.trim().is_empty(),
            !self.game_directory.read(cx).content.trim().is_empty(),
            !self.installation_proton.is_empty(),
        ]
        .into_iter()
        .take_while(|answered| *answered)
        .count()
    }

    pub(super) fn step_text(&self, key: &str) -> String {
        self.i18n.section("installation-steps", key)
    }

    /// One stage: its number and title, with `beside` them, and what is filled in it.
    pub(super) fn stage(
        &self,
        stage: Stage,
        title: &str,
        beside: Option<AnyElement>,
        content: impl IntoElement,
        cx: &App,
    ) -> Div {
        let scale = self.preferences.scale;
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let answered = self.installation_answers(cx);
        let open = self.installation_layout.journey.is_open(stage);
        let done = (stage as usize) < answered;
        let current = open && stage as usize == answered && stage != Stage::Shortcuts;
        let badge = div()
            .relative()
            .flex_shrink_0()
            .size(px(22. * scale))
            .rounded_full()
            .border_1()
            .border_color(if open { accent } else { Hsla::from(rgb(p.muted)).opacity(0.5) })
            .when(done, |badge| badge.bg(accent))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12. * scale))
            .font_weight(FontWeight::BOLD)
            .text_color(if open { accent } else { rgb(p.muted).into() })
            .child(match done {
                true => icon_colored("check", white()).size(px(12. * scale)).into_any_element(),
                false => (stage as usize).to_string().into_any_element(),
            })
            .child(anchor_tracker(self.installation_layout.journey.places[stage as usize].clone()));
        let heading = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(24. * scale))
            .child(badge)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(14. * scale))
                    .font_weight(FontWeight::MEDIUM)
                    .child(self.step_text(title)),
            )
            .children(beside);
        let selector = format!("installation-stage-{}", stage as usize);
        let body = div()
            .debug_selector(move || selector)
            .min_w_0()
            .p(px(12.))
            .rounded(px(13.))
            .border_1()
            .border_color(match (current, done) {
                (true, _) => accent.opacity(0.6),
                (_, true) => accent.opacity(0.22),
                _ => palette(cx).line.into(),
            })
            .bg(palette(cx).card)
            .flex()
            .flex_col()
            .gap(px(9.))
            .child(heading)
            .child(content);
        self.lighting(stage, 13., body, cx)
    }

    /// `body` as bright as its stage is. Nothing in it answers before its turn.
    pub(super) fn lighting(&self, stage: Stage, radius: f32, body: Div, cx: &App) -> Div {
        let journey = &self.installation_layout.journey;
        let accent = Hsla::from(rgb(palette(cx).accent));
        let light = part(journey.light(stage as usize), SCREEN_STARTS, 1.);
        let blocked =
            !journey.is_open(stage) || (self.installation_busy && stage != Stage::Actions);
        body.relative()
            .opacity(ASLEEP + (1. - ASLEEP) * soft(light))
            .children(journey.screen(stage, radius, accent))
            .when(blocked, |body| body.child(div().absolute().inset_0().occlude()))
    }

    pub(super) fn stage_spark(&self, cx: &App) -> Option<AnyElement> {
        self.installation_layout.journey.spark(rgb(palette(cx).accent).into())
    }

    /// Marks where the spark arrives when the stage has no number.
    pub(super) fn stage_place(&self, stage: Stage) -> AnyElement {
        anchor_tracker(self.installation_layout.journey.places[stage as usize].clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn each_answer_opens_the_next_stage_and_losing_one_closes_what_followed() {
        let mut journey = Journey::default();
        let open = |journey: &Journey| journey.lit.iter().filter(|lit| lit.is_some()).count();
        for (answered, stages) in [(0, 1), (1, 2), (4, 5), (5, 7), (1, 2)] {
            journey.answer(answered, true);
            assert_eq!(open(&journey), stages);
            assert!(!journey.is_moving());
        }
    }

    #[core::prelude::v1::test]
    fn stages_that_open_together_light_one_after_the_other() {
        let mut journey = Journey::default();
        journey.answer(ANSWERS, false);
        assert!(journey.is_moving());
        let lit: Vec<_> = journey.lit.iter().map(|lit| lit.unwrap()).collect();
        assert!(lit.windows(2).all(|pair| pair[1] - pair[0] == BEHIND));
    }
}
