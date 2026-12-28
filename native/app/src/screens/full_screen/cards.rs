//! One game of the library: its picture, what it says and what is in focus.
use super::{
    FullScreen,
    library::RECENTS,
    metrics::{BODY, CAPTION, Metrics, SMALL},
};
use crate::{
    screens::library::{artwork, status_badge},
    state::Shell,
    widgets::{focus_nav::Target, icons::icon_colored, palette},
};
use gpui::{prelude::*, *};
use peligames_desktop::library::LibraryGame;

const RADIUS: f32 = 14.;

/// What is drawn of a game, already read from the shell.
pub(super) struct Card {
    id: SharedString,
    area: Bounds<Pixels>,
    focused: bool,
    name: String,
    caption: String,
    art: Option<AnyElement>,
    favorite: bool,
    badge: Option<Div>,
}

impl FullScreen {
    pub(super) fn card(
        &self,
        s: &Shell,
        game: usize,
        target: Target,
        banner: Size<Pixels>,
        metrics: &Metrics,
        cx: &App,
    ) -> Card {
        let game: &LibraryGame = &s.games[game];
        let radius = metrics.px(RADIUS);
        let art = if target.group == RECENTS {
            banner_picture(s, game, radius, banner)
        } else {
            let (width, height) = (target.area.size.width.into(), target.area.size.height.into());
            artwork::artwork(game.info.cover_url.as_deref(), radius, width, height, false)
        };
        let status = s.library_execution.display_status(game.id());
        Card {
            focused: self.options.is_none() && self.library.nav.is(&target.id),
            name: game.info.name.clone(),
            caption: s.library_played(game),
            art,
            favorite: game.favorite,
            badge: status.map(|key| {
                let label = s.i18n.section("gameExecution", key);
                // The badge is drawn with a text of 10 px.
                status_badge(key, label, metrics.of(SMALL / 10.), cx)
            }),
            id: target.id,
            area: target.area,
        }
    }

    pub(super) fn game_card(
        &self,
        card: Card,
        name_height: f32,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = palette(cx);
        let banner = card.id.starts_with(RECENTS);
        let radius = metrics.px(RADIUS);
        let picture = div()
            .relative()
            .size_full()
            .rounded(radius)
            .bg(colors.card2)
            .map(|d| match card.art {
                Some(art) => d.child(art),
                None if banner => d,
                None => d.child(artwork::generic_cover(radius)),
            })
            .when(banner, |d| {
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(radius)
                        .bg(linear_gradient(
                            180.,
                            linear_color_stop(rgba(0x00000014), 0.2),
                            linear_color_stop(rgba(0x000000e6), 1.),
                        )),
                )
                .child(
                    div()
                        .absolute()
                        .left(metrics.px(16.))
                        .right(metrics.px(16.))
                        .bottom(metrics.px(12.))
                        .text_color(white())
                        .child(
                            div()
                                .truncate()
                                .text_size(metrics.px(BODY))
                                .font_weight(FontWeight::BOLD)
                                .child(card.name.clone()),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(metrics.px(SMALL))
                                .child(card.caption),
                        ),
                )
            })
            .when(card.favorite, |d| {
                d.child(
                    div()
                        .debug_selector({
                            let selector = format!("favorite-{}", card.id);
                            move || selector
                        })
                        .absolute()
                        .top(metrics.px(8.))
                        .right(metrics.px(8.))
                        .size(metrics.px(30.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(rgba(0x0a0c12c7))
                        .child(
                            icon_colored("library-heart-filled", rgb(0xff6b81))
                                .size(metrics.px(17.)),
                        ),
                )
            })
            .children(card.badge.map(|badge| {
                div()
                    .absolute()
                    .top(metrics.px(8.))
                    .left(metrics.px(8.))
                    .right(metrics.px(44.))
                    .flex()
                    .child(badge)
            }));
        self.target(card.id, card.area, card.focused, RADIUS, picture, metrics, cx)
            .when(!banner, |d| {
                d.child(
                    div()
                        .absolute()
                        .top(card.area.size.height + metrics.px(8.))
                        .w_full()
                        .h(px(name_height) - metrics.px(8.))
                        .truncate()
                        .text_size(metrics.px(CAPTION))
                        .when(card.focused, |d| d.font_weight(FontWeight::BOLD))
                        .when(!card.focused, |d| d.text_color(rgb(colors.muted)))
                        .child(card.name),
                )
            })
            .into_any_element()
    }
}

/// The picture of a game played recently, always prepared for the same `shape`: it is loaded once
/// and not again for every size it goes through, nor for the background.
pub(super) fn banner_picture(
    s: &Shell,
    game: &LibraryGame,
    radius: Pixels,
    shape: Size<Pixels>,
) -> Option<AnyElement> {
    let (width, height) = (shape.width.into(), shape.height.into());
    artwork::artwork(s.recent_banner(game), radius, width, height, true)
}
