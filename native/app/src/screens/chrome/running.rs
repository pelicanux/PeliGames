//! RunningGamesIndicator.tsx: the games that are open, in the title bar, and what is done with them.
use super::{settings::anchor_contains, *};
use crate::screens::library::{artwork, running::RunningGame};

const BUTTON: &str = "titlebar-running";
/// Between leaving the button and closing what it opened, for the pointer to get there.
const LEAVING: Duration = Duration::from_millis(180);
const WIDTH: f32 = 224.;

#[derive(Default)]
pub struct Running {
    /// Opened with a click: it stays until another one.
    pinned: bool,
    leaving: Option<Task<()>>,
}

impl Shell {
    pub(crate) fn running_indicator(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let games = self.running_games();
        let first = games.first()?;
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let name = self.games[first.index].info.name.clone();
        let progress = match games.len() {
            1 => first.progress(&self.i18n),
            several => format!("+{}", several - 1),
        };
        let anchor = self.hints.register(BUTTON.into(), String::new());
        let width = (f32::from(window.viewport_size().width) * 0.17).clamp(130., 230.);
        let button = div()
            .id(BUTTON)
            .debug_selector(|| BUTTON.into())
            .track_focus(&self.chrome_focus(BUTTON, cx))
            .tab_index(0)
            .relative()
            .child(crate::widgets::hint::anchor(anchor))
            .flex_shrink_0()
            .w(px(width))
            .h(px(30.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(8.))
            .border_1()
            .border_color(accent.opacity(0.3))
            .bg(accent.opacity(0.07))
            .hover(|d| d.bg(accent.opacity(0.16)))
            .cursor_pointer()
            .text_size(px(11.52))
            .text_color(rgb(colors.text))
            .child(dot(accent))
            .child(div().flex_1().min_w_0().truncate().child(name))
            .child(div().flex_shrink_0().text_color(accent).child(progress))
            .on_hover(cx.listener(|s, over, _, cx| s.point_at_running(*over, cx)))
            .on_click(cx.listener(|s, _, w, cx| s.pin_running(w, cx)))
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "down" {
                    s.pin_running(w, cx);
                    cx.stop_propagation();
                }
            }));
        Some(button.into_any_element())
    }

    fn point_at_running(&mut self, over: bool, cx: &mut Context<Self>) {
        self.chrome_ui.running.leaving = None;
        if over {
            if self.chrome_ui.popup.is_none() && !self.chrome_blocked(cx) {
                self.chrome_ui.popup = Some(Popup::Running);
                self.chrome_ui.running.pinned = false;
            }
        } else if self.chrome_ui.popup == Some(Popup::Running) && !self.chrome_ui.running.pinned {
            self.chrome_ui.running.leaving = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(LEAVING).await;
                let _ = this.update(cx, |s, cx| {
                    if s.chrome_ui.popup == Some(Popup::Running) {
                        s.chrome_ui.popup = None;
                        cx.notify();
                    }
                });
            }));
        }
        cx.notify();
    }

    fn pin_running(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.chrome_ui.running.leaving = None;
        if self.chrome_ui.popup == Some(Popup::Running) && self.chrome_ui.running.pinned {
            self.close_chrome_popup(window, cx);
        } else if !self.chrome_blocked(cx) {
            self.chrome_ui.popup = Some(Popup::Running);
            self.chrome_ui.running.pinned = true;
            window.focus(&self.chrome_focus(&stop_id(0), cx));
            cx.notify();
        }
    }

    pub(super) fn running_popup(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.chrome_ui.popup != Some(Popup::Running) {
            return None;
        }
        let games = self.running_games();
        if games.is_empty() {
            self.chrome_ui.popup = None;
            return None;
        }
        let colors = palette(cx);
        let anchor = self.hints.anchors.borrow().get(BUTTON).map(|it| it.bounds.get());
        let anchor = anchor.unwrap_or_default();
        let viewport = window.viewport_size();
        let width = WIDTH * self.preferences.scale.max(1.);
        let left = f32::from(anchor.left());
        let left = left.clamp(8., (f32::from(viewport.width) - width - 8.).max(8.));
        let cards: Vec<_> = games
            .iter()
            .enumerate()
            .map(|(place, game)| self.running_card(place, game, cx))
            .collect();
        let panel = div()
            .id("titlebar-running-popup")
            .debug_selector(|| "titlebar-running-popup".into())
            .occlude()
            .absolute()
            .left(px(left))
            .top(anchor.bottom() + px(8.))
            .w(px(width))
            .max_h(viewport.height - px(70.))
            .overflow_y_scroll()
            .p(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(Hsla::from(rgb(colors.accent)).opacity(0.35))
            .bg(rgb(colors.surface))
            .shadow_lg()
            .font_family(typography::BODY)
            .text_color(rgb(colors.text))
            .flex()
            .flex_col()
            .children(cards)
            .on_hover(cx.listener(|s, over, _, cx| s.point_at_running(*over, cx)))
            .on_mouse_down_out(cx.listener(|s, e: &MouseDownEvent, w, cx| {
                if !anchor_contains(s, BUTTON, e.position) {
                    s.close_chrome_popup(w, cx);
                }
            }))
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" {
                    s.close_chrome_popup(w, cx);
                    cx.stop_propagation();
                }
            }));
        Some(panel.into_any_element())
    }

    fn running_card(
        &self,
        place: usize,
        running: &RunningGame,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let game = &self.games[running.index];
        let (colors, scale) = (palette(cx), self.preferences.scale);
        let accent = Hsla::from(rgb(colors.accent));
        let radius = px(7.);
        let picture = artwork::artwork(game.info.cover_url.as_deref(), radius, 84., 120., false)
            .or_else(|| artwork::generic_cover(&game.info.name, radius));
        let id = game.id().to_owned();
        let opened = id.clone();
        let label = if running.status == "stopping" { "stopping" } else { "cancel" };
        let stop = self
            .running_button(stop_id(place), cx)
            .w_full()
            .debug_selector(move || stop_id(place))
            .gap(px(7.))
            .child(icon(cx, "library-stop").size(px(14.)))
            .child(self.i18n.section("gameExecution", label))
            .when(!running.can_stop(), |d| d.opacity(0.45))
            .on_click(cx.listener(move |s, _, _, cx| {
                // Its place in the library may have changed since it was drawn.
                let game = s.games.iter().find(|game| game.id() == id).cloned();
                if let Some(game) = game.filter(|game| s.game_status(game.id()).is_some()) {
                    s.start_or_stop_game(&game, cx);
                }
            }));
        let details = self
            .running_button(format!("titlebar-running-details-{place}"), cx)
            .debug_selector(move || format!("titlebar-running-details-{place}"))
            .absolute()
            .top(px(10.))
            .right_0()
            .size(px(28.))
            .p_0()
            .text_color(accent)
            .tooltip(crate::widgets::hint::label(self.i18n.modern("details")))
            .child(icon(cx, "external").size(px(14.)))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.chrome_ui.popup = None;
                if let Some(index) = s.games.iter().position(|game| game.id() == opened) {
                    s.library_open(index, cx);
                }
                cx.notify();
            }));
        div()
            .relative()
            .py(px(10.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.))
            .when(place > 0, |d| d.border_t_1().border_color(accent.opacity(0.18)))
            .child(div().w(px(84.)).h(px(120.)).relative().rounded(radius).children(picture))
            .child(
                div()
                    .w_full()
                    .text_center()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(14. * scale))
                            .child(game.info.name.clone()),
                    )
                    .child(
                        div()
                            .mt(px(4.))
                            .text_size(px(12. * scale))
                            .text_color(rgb(colors.muted))
                            .children(self.status_caption(game.id())),
                    ),
            )
            .child(stop)
            .child(details)
            .into_any_element()
    }

    fn running_button(&self, id: String, cx: &mut Context<Self>) -> Stateful<Div> {
        let accent = Hsla::from(rgb(palette(cx).accent));
        button_frame(cx, SharedString::from(id.clone()))
            .track_focus(&self.chrome_focus(&id, cx))
            .tab_index(0)
            .border_color(accent.opacity(0.25))
            .bg(accent.opacity(0.07))
            .hover(|d| d.bg(accent.opacity(0.16)))
            .focus(|d| d.border_color(accent))
    }
}

fn stop_id(place: usize) -> String {
    format!("titlebar-running-stop-{place}")
}

fn dot(accent: Hsla) -> Div {
    div().flex_shrink_0().size(px(5.)).rounded_full().bg(accent).shadow(vec![BoxShadow {
        color: accent.opacity(0.4),
        offset: point(px(0.), px(0.)),
        blur_radius: px(5.),
        spread_radius: px(0.),
    }])
}

#[cfg(test)]
mod tests {
    use crate::{
        navigation::Route,
        screens::{
            appimage::tests::click,
            full_screen::tests::{Mode, games},
            library::cover_mods::tests::give,
        },
    };
    use gpui::{Modifiers, TestAppContext, point, px};

    const POPUP: &str = "titlebar-running-popup";

    #[gpui::test]
    fn pointing_opens_the_popup_and_leaving_closes_it_unless_it_was_clicked(
        cx: &mut TestAppContext,
    ) {
        let mut mode = Mode::window("titlebar-running", games(3, 0), cx);
        mode.change(|shell, _| give(shell, "/fixture/1", true));
        let button = mode.cx.debug_bounds("titlebar-running").unwrap().center();
        let away = point(px(600.), px(600.));
        mode.cx.simulate_mouse_move(button, None, Modifiers::none());
        mode.settle();
        assert!(mode.shows(POPUP));
        mode.cx.simulate_mouse_move(away, None, Modifiers::none());
        mode.settle();
        assert!(!mode.shows(POPUP));

        click(mode.cx, "titlebar-running");
        mode.cx.simulate_mouse_move(away, None, Modifiers::none());
        mode.settle();
        assert!(mode.shows(POPUP) && mode.shows("titlebar-running-stop-0"));
        mode.press("escape");
        mode.settle();
        assert!(!mode.shows(POPUP));

        click(mode.cx, "titlebar-running");
        mode.settle();
        click(mode.cx, "titlebar-running-details-0");
        mode.settle();
        assert!(!mode.shows(POPUP));
        assert_eq!(mode.route(), Route::Game(1));
    }

    #[gpui::test]
    fn it_goes_away_with_the_last_game(cx: &mut TestAppContext) {
        let mut mode = Mode::window("titlebar-running-gone", games(3, 0), cx);
        mode.change(|shell, _| give(shell, "/fixture/1", true));
        click(mode.cx, "titlebar-running");
        mode.settle();
        assert!(mode.shows(POPUP));
        mode.change(|shell, _| give(shell, "/fixture/1", false));
        mode.settle();
        assert!(!mode.shows(POPUP) && !mode.shows("titlebar-running"));
        assert!(mode.shell.read_with(mode.cx, |shell, _| shell.chrome_ui.popup.is_none()));
    }
}
