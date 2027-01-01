//! A game in the list: its cover and, beside it, a panel with what is known about it.
use super::{actions::quick_play, cards::library_launcher, *};
use crate::widgets::{icons::icon_colored, neon, typography};
use peligames_scene::CoverPlatform;

/// The width of the cover, that is what gives the height to the line.
const COVER: f32 = 82.;
const PANEL: f32 = 98.;
/// Of each fact, with the space after it.
const FACTS: [f32; 3] = [126., 126., 116.];
/// What the name and the buttons need before there are facts between them.
const NAME: f32 = 230.;
const BUTTONS: f32 = 146.;

pub(super) fn height(scale: f32) -> f32 {
    COVER * 1.5 * scale
}

impl Shell {
    pub(super) fn library_row(
        &self,
        index: usize,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let game = &self.games[index];
        let scale = self.preferences.scale;
        let status = self.game_status(game.id());
        let focus = &self.library_runtime.focus[&(model::identity(game), false)].handle;
        let hovered = self.library_runtime.hovered == Some(index)
            || (self.keyboard_navigation && focus.contains_focused(window, cx));
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let room = width - (COVER + 14. + NAME + BUTTONS) * scale;
        let mut used = 0.;
        let fits = FACTS.iter().take_while(|fact| {
            used += **fact * scale;
            used <= room
        });
        let facts = fits.count();
        let border = match (status, hovered) {
            (Some(_), _) => accent,
            (None, true) => accent.opacity(0.7),
            (None, false) => rgba(0xffffff1a).into(),
        };
        let panel = div()
            .id(SharedString::from(format!("library-panel-{index}")))
            .debug_selector(move || format!("library-panel-{index}"))
            .flex_1()
            .min_w_0()
            .h(px(PANEL * scale))
            .pl(px(20. * scale))
            .pr(px(10. * scale))
            .rounded(px(16. * scale))
            .border_1()
            .border_color(border)
            .bg(colors.card2)
            .backdrop_blur(px(colors.page_blur))
            .when(neon::active(cx), |d| neon::card(d, if hovered { 1. } else { 0. }, cx))
            .cursor_pointer()
            .flex()
            .items_center()
            .child(self.row_title(game, status, cx))
            .children(self.row_facts(game, status.is_some(), cx).into_iter().take(facts))
            .child(self.row_buttons(index, cx))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |s, event: &MouseDownEvent, window, cx| {
                    s.open_library_context(index, false, event.position, window, cx);
                    cx.stop_propagation();
                }),
            )
            .on_click(cx.listener(move |s, _, _, cx| s.library_open(index, cx)));
        div()
            .id(SharedString::from(format!("game-{index}")))
            .debug_selector(move || format!("game-{index}"))
            .w(px(width))
            .h(px(height(scale)))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(14. * scale))
            .on_hover(cx.listener(move |s, over, _, cx| {
                let hovered = &mut s.library_runtime.hovered;
                if *over && s.route == Route::Library {
                    *hovered = Some(index);
                } else if *hovered == Some(index) {
                    *hovered = None;
                }
                cx.notify();
            }))
            .child(
                div()
                    .w(px(COVER * scale))
                    .flex_shrink_0()
                    .child(self.library_card(index, COVER * scale, window, cx)),
            )
            .child(panel)
            .into_any_element()
    }

    /// The name and, under it, what the game is doing or where it is from.
    fn row_title(&self, game: &LibraryGame, status: Option<&'static str>, cx: &App) -> Div {
        let scale = self.preferences.scale;
        let accent = Hsla::from(rgb(palette(cx).accent));
        let line = div()
            .mt(px(6. * scale))
            .flex()
            .items_center()
            .gap(px(6. * scale))
            .text_size(px(12.5 * scale))
            .line_height(px(18. * scale))
            .text_color(rgb(palette(cx).muted));
        let line = match self.status_caption(game.id()).filter(|_| status.is_some()) {
            Some(caption) => line
                .text_color(accent)
                .font_weight(FontWeight::SEMIBOLD)
                .child(div().size(px(7. * scale)).flex_shrink_0().rounded_full().bg(accent))
                .child(div().min_w_0().truncate().child(caption)),
            None => line
                .children(library_launcher(cx, &game.info.launcher, 14. * scale))
                .child(div().min_w_0().truncate().child(game.info.launcher.clone())),
        };
        div()
            .flex_1()
            .min_w_0()
            .pr(px(16. * scale))
            .child(
                div()
                    .truncate()
                    .font_family(typography::display(cx))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(16. * scale))
                    .line_height(px(23. * scale))
                    .child(game.info.name.clone()),
            )
            .child(line)
    }

    /// From the one that matters most, for a window without room for all of them.
    fn row_facts(&self, game: &LibraryGame, open: bool, cx: &App) -> [Div; 3] {
        let scale = self.preferences.scale;
        let days = model::days_since(game.last_played);
        let last = match days {
            _ if open => self.i18n.modern("today"),
            _ if game.last_played == 0 || days < 0 => self.i18n.modern("neverPlayed"),
            0 => self.i18n.modern("today"),
            1 => self.i18n.modern("yesterday"),
            _ => self.i18n.modern("daysAgo").replace("{n}", &days.to_string()),
        };
        let time = Some(model::playtime(game.minutes)).filter(|time| !time.is_empty());
        let (drawing, platform) = match CoverPlatform::from_kind(game.platform.as_deref()) {
            CoverPlatform::Linux => (Some("library-linux"), "Linux"),
            CoverPlatform::Windows => (Some("library-windows"), "Windows"),
            CoverPlatform::None => (None, "—"),
        };
        let fact = |width: f32, label: &str, drawing: Option<&'static str>, value: String| {
            div()
                .w(px(width * scale))
                .flex_shrink_0()
                .pr(px(14. * scale))
                .child(
                    div()
                        .truncate()
                        .text_size(px(11.5 * scale))
                        .line_height(px(16. * scale))
                        .text_color(rgb(palette(cx).muted))
                        .child(self.i18n.modern(label)),
                )
                .child(
                    div()
                        .mt(px(4. * scale))
                        .flex()
                        .items_center()
                        .gap(px(6. * scale))
                        .text_size(px(13.5 * scale))
                        .line_height(px(19. * scale))
                        .font_weight(FontWeight::SEMIBOLD)
                        .children(drawing.map(|drawing| {
                            icon_colored(drawing, rgb(palette(cx).muted)).size(px(15. * scale))
                        }))
                        .child(div().min_w_0().truncate().child(value)),
                )
        };
        [
            fact(FACTS[0], "playtime", None, time.unwrap_or_else(|| "—".into())),
            fact(FACTS[1], "lastPlayed", None, last),
            fact(FACTS[2], "platform", drawing, platform.into()),
        ]
    }

    fn row_buttons(&self, index: usize, cx: &mut Context<Self>) -> Div {
        let game = &self.games[index];
        let scale = self.preferences.scale;
        let active = self.library_execution.is_active(game.id());
        let plays = game.is_launchable() && !self.open_with_mods(game.id());
        div()
            .relative()
            .w(px(BUTTONS * scale))
            .h(px(54. * scale))
            .flex_shrink_0()
            .child(self.row_favorite(index, cx))
            .children(self.cover_mods_button(index, true, None, cx))
            .children(plays.then(|| {
                let stopping = self.library_execution.is_stopping(game.id());
                quick_play(index, false, active, stopping, 1., scale, None, cx)
            }))
    }

    fn row_favorite(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let scale = self.preferences.scale;
        let favorite = self.games[index].favorite;
        let (drawing, ink) = if favorite {
            ("library-heart-filled", 0xff5c8a)
        } else {
            ("library-heart", palette(cx).muted)
        };
        div()
            .id(SharedString::from(format!("library-favorite-{index}")))
            .debug_selector(move || format!("library-favorite-{index}"))
            .tab_index(0)
            .absolute()
            .right(px(102. * scale))
            .top(px(8. * scale))
            .size(px(38. * scale))
            .rounded_full()
            .cursor_pointer()
            .hover(|d| d.bg(rgba(0xffffff14)))
            .flex()
            .items_center()
            .justify_center()
            .child(icon_colored(drawing, rgb(ink)).size(px(19. * scale)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |s, event: &ClickEvent, _, cx| {
                // The keyboard already answered when the key went down.
                if matches!(event, ClickEvent::Mouse(_)) {
                    s.library_favorite(index, cx);
                }
                cx.stop_propagation();
            }))
            .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, cx| {
                if ["enter", "space"].contains(&event.keystroke.key.as_str()) {
                    s.library_favorite(index, cx);
                    cx.stop_propagation();
                }
            }))
    }
}
