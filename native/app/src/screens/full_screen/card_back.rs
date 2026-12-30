//! What is written on the back of a card: the game, its history and what can be done with it.
use super::{
    FullScreen,
    game::{DETAILS, FAVORITE, MODS, MORE, PLAY, Page},
    metrics::{BODY, Metrics, SMALL},
};
use crate::{
    screens::library::play_state::Obstacle,
    widgets::{focus_nav::Target, icons::icon_colored},
};
use gpui::{prelude::*, *};

const GAP: f32 = 6.;
pub(super) const RADIUS: f32 = 10.;

/// Where everything goes, from the corner of the card.
#[derive(Clone, Debug)]
pub(super) struct Places {
    text: Bounds<Pixels>,
    /// The button that plays, or that solves what does not let the game start.
    play: Bounds<Pixels>,
    /// The button of the mods, in the games that have it.
    mods: Option<Bounds<Pixels>>,
    rest: [Bounds<Pixels>; 2],
    /// The rest has room only for the pictures.
    small: bool,
}

impl Places {
    /// A card that is standing has the buttons in one column; one that is lying, in two.
    fn new(card: Size<Pixels>, mods: bool, metrics: &Metrics) -> Self {
        let (width, height) = (f32::from(card.width), f32::from(card.height));
        let gap = metrics.of(GAP);
        let place = |x: f32, y: f32, width: f32, height: f32| {
            Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
        };
        if width > height {
            let margin = metrics.of(18.);
            let column = (width - 2. * margin - metrics.of(20.)) / 2.;
            let right = width - margin - column;
            let button = metrics.of(52.);
            let last = height - margin - button;
            let first = last - gap - button;
            return Self {
                text: place(margin, margin, width - 2. * margin, first - gap - margin),
                play: place(margin, last, column, button),
                mods: mods.then(|| place(margin, first, column, button)),
                small: false,
                rest: [first, last].map(|top| place(right, top, column, button)),
            };
        }
        let margin = metrics.of(12.);
        let inside = width - 2. * margin;
        let (play, button) = (metrics.of(50.), metrics.of(42.));
        let row = |from_last: f32| height - margin - button - from_last * (button + gap);
        let top = row(1.) - gap - play;
        let rest = if mods {
            let half = (inside - gap) / 2.;
            [margin, margin + half + gap].map(|left| place(left, row(0.), half, button))
        } else {
            [1., 0.].map(|from_last| place(margin, row(from_last), inside, button))
        };
        Self {
            text: place(margin, margin, inside, top - gap - margin),
            play: place(margin, top, inside, play),
            mods: mods.then(|| place(margin, row(1.), inside, button)),
            rest,
            small: mods,
        }
    }
}

/// What the window solves for the game to start from here.
fn to_solve(page: &Page) -> Option<Obstacle> {
    page.state.obstacle().filter(|obstacle| *obstacle != Obstacle::Busy)
}

impl FullScreen {
    /// Gives the buttons of the back to the focus and tells where they are.
    pub(super) fn write_back(
        &mut self,
        page: &Page,
        card: Size<Pixels>,
        metrics: &Metrics,
    ) -> Places {
        let places = Places::new(card, page.mods.is_some(), metrics);
        let first = if to_solve(page).is_some() { MORE } else { PLAY };
        let [details, favorite] = places.rest;
        let mods = places.mods.map(|area| (MODS, area));
        let targets = [(first, places.play)]
            .into_iter()
            .chain(mods)
            .chain([(DETAILS, details), (FAVORITE, favorite)])
            .map(|(id, area)| Target { id: id.into(), group: "card", area });
        let targets = targets.collect();
        if let Some(card) = &mut self.card {
            card.nav.sync(targets);
        }
        places
    }

    pub(super) fn card_back(
        &self,
        page: &Page,
        places: Places,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let covered = self.covered();
        let focused = |id: &str| !covered && self.card().is_some_and(|card| card.nav.is(id));
        let first = if to_solve(page).is_some() {
            let label = self.text("solve", cx);
            let face = plate(("settings", white()), Some(label), focused(MORE), metrics);
            self.target(MORE.into(), places.play, focused(MORE), RADIUS, face, metrics, cx)
                .into_any_element()
        } else {
            self.play_button(page, places.play, focused(PLAY), metrics, cx)
        };
        let mods = page.mods.as_ref().zip(places.mods).map(|(button, area)| {
            let ink = if button.running { rgb(0xff8b95).into() } else { white() };
            let label = Some(button.label.clone());
            let face = plate((button.icon(), ink), label, focused(MODS), metrics)
                .when(!button.enabled, |d| d.opacity(0.5));
            self.target(MODS.into(), area, focused(MODS), RADIUS, face, metrics, cx)
                .into_any_element()
        });
        let favorite = if page.game.favorite {
            (("library-heart-filled", rgb(0xff6b81).into()), "favorited")
        } else {
            (("library-heart", white()), "favorite")
        };
        let rest = [
            (DETAILS, (("library-info", white()), "details")),
            (FAVORITE, favorite),
        ];
        let buttons = rest.into_iter().zip(places.rest).map(|((id, (icon, label)), area)| {
            let focused = focused(id);
            let label = (!places.small).then(|| self.text(label, cx));
            let face = plate(icon, label, focused, metrics);
            self.target(id.into(), area, focused, RADIUS, face, metrics, cx).into_any_element()
        });
        let buttons: Vec<_> = buttons.collect();
        let mut back = vec![self.card_text(page, places.text, metrics, cx), first];
        back.extend(mods.into_iter().chain(buttons));
        back
    }

    fn card_text(
        &self,
        page: &Page,
        area: Bounds<Pixels>,
        metrics: &Metrics,
        cx: &App,
    ) -> AnyElement {
        let failed = page.failure.is_some() && !page.state.active;
        let busy = page.state.obstacle() == Some(Obstacle::Busy);
        let line = if let Some(obstacle) = to_solve(page) {
            self.text(reason(obstacle), cx)
        } else if failed {
            self.text("failed", cx)
        } else if busy {
            self.text(reason(Obstacle::Busy), cx)
        } else {
            page.elapsed.clone().unwrap_or_else(|| page.played.clone())
        };
        div()
            .absolute()
            .left(area.left())
            .top(area.top())
            .w(area.size.width)
            .h(area.size.height)
            .overflow_hidden()
            .text_color(white())
            .child(
                div()
                    .text_size(metrics.px(BODY - 1.))
                    .line_height(relative(1.25))
                    .font_weight(FontWeight::BOLD)
                    .line_clamp(2)
                    .child(page.game.info.name.clone()),
            )
            .child(
                div()
                    .debug_selector(|| "full-screen-card-history".into())
                    .mt(metrics.px(2.))
                    .text_size(metrics.px(SMALL))
                    .line_height(relative(1.3))
                    .text_color(if failed { rgb(0xff9b9b).into() } else { white().opacity(0.78) })
                    .line_clamp(3)
                    .child(line),
            )
            .into_any_element()
    }
}

fn reason(obstacle: Obstacle) -> &'static str {
    match obstacle {
        Obstacle::Reserved => "reserved",
        Obstacle::NotLaunchable => "not_launchable",
        Obstacle::SteamSetup => "steam_setup",
        Obstacle::Busy => "window_busy",
    }
}

/// A button as a plate of glass over the picture. Without a label, the icon is in its middle.
fn plate(
    (icon, ink): (&str, Hsla),
    label: Option<String>,
    focused: bool,
    metrics: &Metrics,
) -> Div {
    let light = |strength: f32| white().opacity(if focused { strength * 2. } else { strength });
    div()
        .size_full()
        .px(metrics.px(12.))
        .flex()
        .items_center()
        .gap(metrics.px(10.))
        .when(label.is_none(), |d| d.justify_center())
        .rounded(metrics.px(RADIUS))
        .border_1()
        .border_color(light(0.16))
        .bg(light(0.1))
        .text_size(metrics.px(SMALL + 1.))
        .text_color(white())
        .font_weight(FontWeight::SEMIBOLD)
        .child(icon_colored(icon, ink).flex_shrink_0().size(metrics.px(17.)))
        .children(label.map(|label| div().min_w_0().truncate().child(label)))
}

#[cfg(test)]
mod tests {
    use super::{Metrics, Places};
    use gpui::{Bounds, Point, px, size};

    #[test]
    fn everything_fits_in_the_smallest_cards_without_touching() {
        for (width, height, scale) in
            [(191., 283., 1.), (174., 257., 0.8), (287., 427., 1.35), (460., 240., 1.), (368., 192., 0.8)]
        {
            let metrics = Metrics { width: 1280. * scale, height: 800. * scale, scale };
            for mods in [false, true] {
                let places = Places::new(size(px(width), px(height)), mods, &metrics);
                assert!(places.text.size.height >= metrics.px(60.), "{width}x{height}: {places:?}");
                let all = [places.text, places.play].into_iter().chain(places.mods);
                let all: Vec<_> = all.chain(places.rest).collect();
                assert_eq!(all.len(), if mods { 5 } else { 4 });
                let card = Bounds::new(Point::default(), size(px(width), px(height)));
                for (index, area) in all.iter().enumerate() {
                    assert!(card.contains(&area.origin) && card.contains(&area.bottom_right()));
                    let rest = &all[index + 1..];
                    assert!(rest.iter().all(|other| !area.intersects(other)), "{places:?}");
                }
            }
        }
    }
}
