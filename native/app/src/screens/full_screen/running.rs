//! The game that is open, at the top of the screen, and the way to it.
use super::{
    Event, FullScreen,
    bar::{GROUP, end_width},
    library::COVERS,
    metrics::{HEADER, Metrics, SMALL},
    parts::RADIUS,
};
use crate::{
    screens::library::model,
    widgets::{
        focus_nav::{Target, ring},
        palette,
    },
};
use gpui::{prelude::*, *};

pub(super) const RUNNING: &str = "full-screen-running";

/// After the buttons of the top, for the directions.
pub(super) fn target(metrics: &Metrics) -> Target {
    let start = metrics.width - end_width(metrics) + metrics.of(280.);
    Target {
        id: RUNNING.into(),
        group: GROUP,
        area: Bounds::new(
            point(px(start), -metrics.px(HEADER)),
            size(metrics.px(60.), metrics.px(HEADER / 2.)),
        ),
    }
}

impl FullScreen {
    pub(super) fn running_mark(
        &self,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let shell = self.shell.upgrade()?;
        let s = shell.read(cx);
        let games = s.running_games();
        let first = games.first()?;
        let name = s.games[first.index].info.name.clone();
        let progress = match games.len() {
            1 => first.progress(&s.i18n),
            several => format!("+{}", several - 1),
        };
        let accent = Hsla::from(rgb(palette(cx).accent));
        let focused = !self.covered() && !self.visiting && self.library.nav.is(RUNNING);
        Some(
            div()
                .id(RUNNING)
                .debug_selector(|| RUNNING.into())
                .relative()
                .flex_shrink_0()
                .max_w(metrics.px(300.))
                .px(metrics.px(12.))
                .py(metrics.px(6.))
                .flex()
                .items_center()
                .gap(metrics.px(8.))
                .rounded(metrics.px(RADIUS / 2.))
                .bg(accent.opacity(0.14))
                .hover(|d| d.bg(accent.opacity(0.26)))
                .cursor_pointer()
                .text_size(metrics.px(SMALL + 1.))
                .child(div().flex_shrink_0().size(metrics.px(8.)).rounded_full().bg(accent))
                .child(div().min_w_0().truncate().child(name))
                .child(div().flex_shrink_0().text_color(accent).child(progress))
                .when(focused, |d| {
                    let ring = ring(metrics.of(RADIUS / 2.), metrics.scale, cx);
                    d.child(ring.debug_selector(|| "full-screen-ring".into()))
                })
                .on_click(cx.listener(|s, _, _, cx| {
                    if s.visiting {
                        s.show_running(cx);
                    } else {
                        s.press(&RUNNING.into(), cx);
                    }
                })),
        )
    }

    /// Turns the cover of the game that is open, where it can be closed. When it is not among the
    /// games on the screen, its page of the window is opened.
    pub(super) fn show_running(&mut self, cx: &mut Context<Self>) -> bool {
        let identity = self.shell.upgrade().and_then(|shell| {
            let s = shell.read(cx);
            Some(model::identity(&s.games[s.running_games().first()?.index]))
        });
        let Some(identity) = identity else {
            return false;
        };
        let cover = SharedString::from(format!("{COVERS}:{identity}"));
        if !self.visiting && self.library.nav.has(&cover) {
            self.library.nav.focus(&cover);
            self.turn_card(cover, identity, cx);
        } else {
            cx.emit(Event::OpenGame(identity));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::RUNNING;
    use crate::screens::{
        appimage::tests::click,
        full_screen::tests::{Mode, games},
        library::cover_mods::tests::give,
    };
    use gpui::TestAppContext;

    const COVER: &str = "cover:PeliGames:/fixture/1";

    #[gpui::test]
    fn the_open_game_is_reached_from_the_top_and_its_cover_is_turned(cx: &mut TestAppContext) {
        let mut mode = Mode::open("full-screen-running", games(8, 0), cx);
        assert!(!mode.shows(RUNNING));
        mode.change(|shell, _| give(shell, "/fixture/1", true));
        assert!(mode.shows(RUNNING) && mode.shows("running-frame"));
        mode.press("up up right right right right right right right");
        assert_eq!(mode.focused(), RUNNING);
        mode.press("enter");
        mode.settle();
        assert!(mode.shows("full-screen-card"));
        mode.press("escape");
        mode.settle();
        assert_eq!(mode.focused(), COVER);
        click(mode.cx, RUNNING);
        mode.settle();
        assert!(mode.shows("full-screen-card"));
    }

    #[gpui::test]
    fn the_mark_goes_away_with_the_focus_that_it_had(cx: &mut TestAppContext) {
        let mut mode = Mode::open("full-screen-running-gone", games(8, 0), cx);
        mode.change(|shell, _| give(shell, "/fixture/1", true));
        mode.press("up up right right right right right right right");
        assert_eq!(mode.focused(), RUNNING);
        mode.change(|shell, _| give(shell, "/fixture/1", false));
        mode.settle();
        assert!(!mode.shows(RUNNING));
        assert!(mode.shows("full-screen-ring"), "the focus went to something else");
    }
}
