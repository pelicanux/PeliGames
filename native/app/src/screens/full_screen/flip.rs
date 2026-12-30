//! A game of the library turned over in its place, like a card. Its back, in `card_back`, has
//! what can be done with the game.
use super::{
    Event, FullScreen,
    cards::RADIUS,
    game::{PLAY, Page},
    library::{COVERS, RECENTS},
    lift::ROOM,
    metrics::Metrics,
};
use crate::{
    screens::library::{
        artwork,
        cover_launch::Source,
        picture::Picture,
        turned_cover::{Faces, paint_turned},
    },
    widgets::{
        focus_nav::{FocusNav, Target},
        glide::Glide,
        palette,
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::game_details::Metadata;
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

const TURN: Duration = Duration::from_millis(460);
/// How far it has turned when what is written on the back starts to appear.
const WRITTEN: f32 = 0.86;

pub(super) struct Flip {
    /// The target of the library that turned.
    id: SharedString,
    pub identity: String,
    pub nav: FocusNav,
    pub metadata: Option<Metadata>,
    /// 0 is the front and 1 is the back.
    turn: Glide,
    /// On its way back to the front.
    leaving: bool,
    /// Where it is in the content of the library.
    area: Bounds<Pixels>,
    radius: f32,
    /// What was painted last.
    faces: Rc<RefCell<Faces>>,
}

impl Flip {
    /// Whether it is not on its way back to the front.
    pub fn is_open(&self) -> bool {
        !self.leaving
    }

    pub fn is(&self, id: &str) -> bool {
        self.id == id
    }
}

impl FullScreen {
    /// The turned card, while it can be used.
    pub(super) fn card(&self) -> Option<&Flip> {
        self.card.as_ref().filter(|card| card.is_open())
    }

    pub(super) fn turn_card(&mut self, id: SharedString, identity: String, cx: &mut Context<Self>) {
        cx.emit(Event::ReadMetadata(identity.clone()));
        let now = cx.background_executor().now();
        let mut turn = match self.card.take() {
            Some(card) if card.id == id => card.turn,
            _ => Glide::at(0.),
        };
        turn.turn(1., (!self.reduced).then_some(TURN), now);
        self.card = Some(Flip {
            id,
            identity,
            nav: Default::default(),
            metadata: None,
            turn,
            leaving: false,
            area: Default::default(),
            radius: 0.,
            faces: Default::default(),
        });
    }

    /// Shows the front again. Returns whether there was a card turned over.
    pub(super) fn turn_back(&mut self, cx: &App) -> bool {
        let now = cx.background_executor().now();
        let Some(card) = self.card.as_mut().filter(|card| card.is_open()) else {
            return false;
        };
        card.leaving = true;
        card.turn.turn(0., (!self.reduced).then_some(TURN), now);
        true
    }

    /// Where the card leaves from when its game starts.
    pub(super) fn card_source(&self) -> Option<Source> {
        let card = self.card()?;
        Some(Source {
            bounds: self.library.on_screen(card.area),
            radius: card.radius,
            back: card.faces.borrow().back.clone(),
        })
    }

    /// Follows the game of the card to where it is now among `targets`.
    pub(super) fn settle_card(&mut self, targets: &[Target], metrics: &Metrics, now: Instant) {
        let Some(card) = &mut self.card else {
            return;
        };
        match targets.iter().find(|target| card.is(&target.id)) {
            Some(target) if !card.leaving || card.turn.moving(now) => {
                // As big as when it is lifted, to turn without a jump.
                let room = if target.group == COVERS { ROOM / 2. } else { 0. };
                card.area = target.area.dilate(metrics.px(room));
                card.radius = metrics.of(RADIUS);
            }
            _ => self.card = None,
        }
    }

    /// The card and, under it, what keeps the rest of the library waiting.
    pub(super) fn card_layer(
        &mut self,
        metrics: &Metrics,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<[AnyElement; 2]> {
        let card = self.card.as_ref()?;
        let Some(page) = self.page_of(&card.identity, card.metadata.as_ref(), cx) else {
            self.card = None;
            return None;
        };
        let now = cx.background_executor().now();
        let turn = card.turn.value(now);
        let written = ((turn - WRITTEN) / (1. - WRITTEN)).clamp(0., 1.);
        let (area, radius, leaving) = (card.area, card.radius, card.leaving);
        let picture = self.picture(&page, card.id.starts_with(RECENTS), metrics, cx);
        // What flies when the game starts is always the cover: it is ready by then.
        let cover = self.picture(&page, false, metrics, cx);
        let faces = card.faces.clone();
        let covered = self.covered();
        let back = (!leaving).then(|| self.write_back(&page, area.size, metrics));
        let focused = back.is_some() && !covered && self.card.as_ref()?.nav.is(PLAY);
        self.play.point(focused && written == 1.);
        if turn != self.card.as_ref()?.turn.target() || self.play.moving(page.clock) {
            window.request_animation_frame();
        }
        let accent = Hsla::from(rgb(palette(cx).accent));
        let back = back
            .filter(|_| written > 0. && !self.launching)
            .map(|places| self.card_back(&page, places, metrics, cx));
        let shade = div()
            .id("full-screen-card-shade")
            .debug_selector(|| "full-screen-card-shade".into())
            .absolute()
            .inset_0()
            .bg(rgb(palette(cx).background))
            .opacity(0.55 * turn)
            .when(!leaving, |d| {
                d.occlude()
                    .on_click(cx.listener(|s, _, _, cx| s.run(super::input::Command::Back, cx)))
            });
        let drawing = canvas(
            move |_, window, cx| {
                cover.sharp(window, cx);
                let loaded =
                    Faces { front: picture.sharp(window, cx), back: picture.blurred(window, cx) };
                *faces.borrow_mut() = loaded.clone();
                loaded
            },
            move |area, faces, window, _| paint_turned(window, area, radius, turn, &faces),
        );
        let card = div()
            .debug_selector(|| "full-screen-card".into())
            .absolute()
            .left(area.left())
            .top(area.top())
            .w(area.size.width)
            .h(area.size.height)
            .rounded(px(radius))
            // A click on the card is not one on the shade, which would turn it back.
            .when(!leaving, |d| d.occlude())
            .when(self.launching, |d| d.opacity(0.))
            .when(written > 0., |d| {
                d.shadow(vec![
                    BoxShadow {
                        color: accent.opacity(0.42 * written),
                        offset: Point::default(),
                        blur_radius: metrics.px(26.),
                        spread_radius: metrics.px(1.),
                    },
                    BoxShadow {
                        color: black().opacity(0.6 * written),
                        offset: point(px(0.), metrics.px(14.)),
                        blur_radius: metrics.px(28.),
                        spread_radius: px(0.),
                    },
                ])
            })
            .child(drawing.absolute().inset_0())
            .children(back.map(|back| {
                div()
                    .absolute()
                    .inset_0()
                    .opacity(written)
                    .rounded(px(radius))
                    .border(metrics.px(1.5))
                    .border_color(accent.opacity(0.7))
                    .child(div().absolute().inset(-metrics.px(1.5)).children(back))
            }));
        Some([shade.into_any_element(), card.into_any_element()])
    }

    fn picture(&self, page: &Page, banner: bool, metrics: &Metrics, cx: &App) -> Picture {
        let shell = self.shell.upgrade();
        let source = shell.as_ref().and_then(|shell| {
            let game = &page.game;
            let generic = || artwork::generic_source(&game.info.name);
            if banner {
                shell.read(cx).recent_banner(game)
            } else {
                Some(artwork::available(&game.info.cover_url).unwrap_or_else(generic))
            }
        });
        let size = super::carousel::chosen_size(metrics);
        Picture::new(source, size.width.into(), size.height.into(), banner)
    }
}
