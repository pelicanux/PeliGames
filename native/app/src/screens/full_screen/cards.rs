//! One game of the library: its picture, what it says and what is in focus.
use super::{
    FullScreen,
    library::RECENTS,
    lift::{Frame, ROOM},
    metrics::{BODY, CAPTION, Metrics, SMALL},
};
use crate::{
    scene_bridge::{CoverSurface, paint_cover_scene},
    screens::library::{artwork, status_badge},
    state::Shell,
    widgets::{focus_nav::Target, icons::icon_colored, palette, pixel},
};
use gpui::{prelude::*, *};
use peligames_desktop::library::LibraryGame;

pub(super) const RADIUS: f32 = 14.;

/// What is drawn of a game, already read from the shell.
pub(super) struct Card {
    id: SharedString,
    area: Bounds<Pixels>,
    pub focused: bool,
    name: String,
    caption: String,
    art: Option<AnyElement>,
    lifted: Option<Frame>,
    favorite: bool,
    badge: Option<Div>,
    /// What is drawn over it while it is held, and how it shakes or shrinks.
    held: Option<AnyElement>,
    shake: (f32, f32, f32),
    /// It is in the middle of the screen, about to start.
    away: bool,
}

impl FullScreen {
    pub(super) fn library_card(
        &self,
        s: &Shell,
        index: usize,
        target: Target,
        banner: Size<Pixels>,
        metrics: &Metrics,
        cx: &App,
    ) -> Card {
        let game: &LibraryGame = &s.games[index];
        let radius = metrics.px(RADIUS);
        let recent = target.group == RECENTS;
        let art = if recent {
            banner_picture(s, game, radius, banner)
        } else {
            let (width, height) = (target.area.size.width.into(), target.area.size.height.into());
            artwork::artwork(game.info.cover_url.as_deref(), radius, width, height, false)
        };
        let status = s.library_execution.display_status(game.id());
        Card {
            focused: !self.covered() && self.library.nav.is(&target.id),
            name: game.info.name.clone(),
            caption: s.library_played(game),
            art,
            lifted: (!recent).then(|| s.scene.frame(index, CoverSurface::FullScreen)).flatten(),
            favorite: game.favorite,
            badge: status.map(|key| {
                let label = s.i18n.section("gameExecution", key);
                // The badge is drawn with a text of 10 px.
                status_badge(key, label, metrics.of(SMALL / 10.), cx)
            }),
            held: s.card_hold_overlay(
                game,
                radius.into(),
                false,
                (target.area.size.width.into(), target.area.size.height.into()),
                cx,
            ),
            shake: s.card_hold_transform(game),
            away: s.is_cover_launched_away(game),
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
        let pose = card.lifted.as_ref().map(|(_, pose)| *pose).unwrap_or_default();
        let room = ROOM * pose.hover;
        // The mark of a favorite goes with its corner of the cover.
        let corner = size(card.area.size.width, card.area.size.height) / metrics.scale / 2.;
        let mark = pose.project_offset(f32::from(corner.width) - 23., 23. - f32::from(corner.height));
        // A lifted cover leaves the place that the wood is around.
        let framed = pixel::active(cx) && card.lifted.is_none();
        let picture = div()
            .relative()
            .size_full()
            .rounded(radius)
            .map(|d| match (card.lifted, card.art) {
                (Some((image, _)), _) => d.child(
                    canvas(|_, _, _| (), move |area, _, window, _| paint_cover_scene(window, area, image))
                        .absolute()
                        .inset_0(),
                ),
                (None, Some(art)) => d.bg(colors.card2).child(art),
                (None, None) if banner => d.bg(colors.card2),
                (None, None) => d.child(artwork::generic_cover(radius)),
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
                        .top(metrics.px(8. + mark.1))
                        .right(metrics.px(8. - mark.0))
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
        let (scale, x, y) = card.shake;
        let picture = div()
            .relative()
            .size_full()
            .when(card.away, |d| d.opacity(0.))
            .child(
                div()
                    .absolute()
                    .left(card.area.size.width * ((1. - scale) / 2.) + px(x))
                    .top(card.area.size.height * ((1. - scale) / 2.) + px(y))
                    .w(card.area.size.width * scale)
                    .h(card.area.size.height * scale)
                    .child(picture)
                    .when(framed, |d| d.child(pixel::frame(if card.focused { 1. } else { 0. }))),
            )
            .children(card.held);
        let id = card.id.clone();
        self.target_with_room(card.id, card.area, card.focused, (RADIUS, room), picture, metrics, cx)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, _, _, cx| {
                    s.library.nav.focus(&id);
                    // A touch has no movement before it, and what it presses must not move.
                    s.library.pointed = true;
                    s.press_game(cx);
                }),
            )
            .on_mouse_up_out(MouseButton::Left, cx.listener(|s, _, _, cx| s.cancel_press(cx)))
            .when(!banner, |d| {
                d.child(
                    div()
                        .absolute()
                        .top(card.area.size.height + metrics.px(8. + room))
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
