//! How the game goes on Linux: two words beside its name and the rest in the overview.
use super::*;
use crate::widgets::icons::icon_colored;
use peligames_desktop::game_details::{LinuxSupport, Rating, Tier};

const TEXTS: &str = "linux-support";
const GREEN: u32 = 0x59bf40;
const YELLOW: u32 = 0xffc82c;
const RED: u32 = 0xff5c5c;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum LinuxState {
    #[default]
    Unasked,
    Asking,
    /// `None` is a game that Steam does not have.
    Known(Option<LinuxSupport>),
    Failed,
}

fn tier_look(tier: Tier) -> (&'static str, u32) {
    match tier {
        Tier::Platinum => ("platinum", 0xb4c7dc),
        Tier::Gold => ("gold", 0xe0bf3f),
        Tier::Silver => ("silver", 0xa6a6a6),
        Tier::Bronze => ("bronze", 0xcd7f32),
        Tier::Borked => ("borked", RED),
    }
}

fn rating_look(rating: Rating) -> (&'static str, u32) {
    match rating {
        Rating::Verified => ("verified", GREEN),
        Rating::Playable => ("playable", YELLOW),
        Rating::Unsupported => ("unsupported", RED),
    }
}

impl Shell {
    fn linux_text(&self, key: &str) -> String {
        self.i18n.section(TEXTS, key)
    }

    pub(super) fn ask_linux_support(
        &mut self,
        game: LibraryGame,
        key: String,
        token: Arc<()>,
        cx: &mut Context<Self>,
    ) {
        if cfg!(test) || matches!(self.details_runtime.linux, LinuxState::Known(_)) {
            return;
        }
        self.details_runtime.linux = LinuxState::Asking;
        let host = self.services.clone();
        cx.spawn(async move |this, cx| {
            let answer =
                cx.background_executor().spawn(async move { host.linux_support(&game) }).await;
            let _ = this.update(cx, |s, cx| {
                if s.detail_matches(&key, &token) {
                    s.details_runtime.linux = answer.map_or(LinuxState::Failed, LinuxState::Known);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Only the verdicts: what people say and what Valve tested.
    pub(super) fn linux_chips(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let LinuxState::Known(Some(support)) = &self.details_runtime.linux else {
            return Vec::new();
        };
        let tier = support.reports.as_ref().and_then(|reports| reports.tier).map(tier_look);
        let deck = support.deck.map(rating_look);
        let verdicts = [("proton", "ProtonDB", tier), ("library-steam", "Steam Deck", deck)];
        verdicts
            .into_iter()
            .filter_map(|(drawing, source, look)| Some((drawing, source, look?)))
            .map(|(drawing, source, (key, color))| {
                let size = px(11. * self.details_scale());
                let chip = self
                    .details_chip(self.linux_text(key), cx)
                    .flex()
                    .flex_row_reverse()
                    .items_center()
                    .gap(size * 0.45)
                    .border_color(Hsla::from(rgb(color)).opacity(0.45))
                    .child(icon_colored(drawing, rgb(color)).size(size));
                let hint = format!("{source}: {}", self.linux_text(&format!("{key}_means")));
                self.hinted_chip(format!("details-linux-{drawing}"), chip, hint, cx)
            })
            .collect()
    }

    pub(super) fn linux_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let support = match &self.details_runtime.linux {
            LinuxState::Unasked => return None,
            LinuxState::Asking | LinuxState::Failed | LinuxState::Known(None) => None,
            LinuxState::Known(Some(support)) => Some(support),
        };
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let reports = support.and_then(|support| support.reports.as_ref());
        let tier = reports.and_then(|reports| reports.tier).map(tier_look);
        let count = reports.map(|reports| match reports.total {
            1 => self.linux_text("one_report"),
            total => self.linux_text("reports").replace("{n}", &total.to_string()),
        });
        let (headline, means) = match (support, tier, count) {
            (None, ..) if self.details_runtime.linux == LinuxState::Failed => {
                (self.linux_text("failed"), Some("failed_means".into()))
            }
            (None, ..) if self.details_runtime.linux == LinuxState::Asking => {
                (self.linux_text("asking"), None)
            }
            (None, ..) => (self.linux_text("missing"), Some("missing_means".into())),
            (_, Some((key, _)), Some(count)) => {
                (format!("{} · {count}", self.linux_text(key)), Some(format!("{key}_means")))
            }
            (_, None, Some(count)) => (count, Some("few_means".into())),
            _ => (self.linux_text("no_reports"), Some("no_reports_means".into())),
        };
        let ink = tier.map_or(rgb(colors.muted), |(_, color)| rgb(color));
        let small = || div().text_size(px(12. * scale)).text_color(rgb(colors.muted));
        let told = div()
            .flex_1()
            .min_w(px(220.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(small().text_size(px(11. * scale)).child(self.linux_text("title")))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(icon_colored("proton", ink).size(px(16. * scale)))
                    .child(
                        div()
                            .text_size(px(14. * scale))
                            .font_weight(FontWeight::BOLD)
                            .child(headline),
                    ),
            )
            .children(means.map(|key| small().child(self.linux_text(&key))))
            .children(
                support
                    .filter(|support| support.by_name)
                    .map(|_| small().child(self.linux_text("by_name"))),
            );
        let card = div()
            .debug_selector(|| "details-linux-card".into())
            .flex_shrink_0()
            .w_full()
            .min_w_0()
            .px(px(12.))
            .py(px(10.))
            .rounded(px(11.))
            .border_1()
            .border_color(colors.line)
            .bg(super::material::panel_background(colors))
            .when(!colors.opaque, |d| d.backdrop_blur(px(colors.panel_blur)))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(14.))
            .child(told);
        let Some(support) = support else {
            return Some(card.into_any_element());
        };
        let tests = self.linux_tests(support).into_iter().map(|(label, value, color)| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(small().text_size(px(11. * scale)).child(label))
                .child(
                    div()
                        .text_size(px(13. * scale))
                        .font_weight(FontWeight::BOLD)
                        .when_some(color, |d, color| d.text_color(rgb(color)))
                        .child(value),
                )
        });
        let tests = div().flex().flex_wrap().gap_x(px(20.)).gap_y(px(8.)).children(tests);
        Some(card.child(tests).child(self.reports_button(support, cx)).into_any_element())
    }

    /// The label, the value and the color of each thing that the store tells.
    fn linux_tests(&self, support: &LinuxSupport) -> Vec<(String, String, Option<u32>)> {
        let mut tests = Vec::new();
        let mut add = |label: String, (key, color): (&str, Option<u32>)| {
            tests.push((label, self.linux_text(key), color));
        };
        let reports = support.reports.as_ref();
        let latest = reports.and_then(|it| it.trending.filter(|latest| it.tier != Some(*latest)));
        if let Some((key, color)) = latest.map(tier_look) {
            add(self.linux_text("latest"), (key, Some(color)));
        }
        add(self.linux_text("native"), (if support.native { "yes" } else { "no" }, None));
        for (device, rating) in [("Steam Deck", support.deck), ("Steam Machine", support.machine)] {
            if let Some((key, color)) = rating.map(rating_look) {
                add(device.into(), (key, Some(color)));
            }
        }
        if let Some(works) = support.steamos {
            let look = if works { ("compatible", Some(GREEN)) } else { ("unsupported", Some(RED)) };
            add("SteamOS".into(), look);
        }
        tests
    }

    fn reports_button(&self, support: &LinuxSupport, cx: &mut Context<Self>) -> Stateful<Div> {
        const ID: &str = "details-linux-reports";
        let scale = self.preferences.scale;
        let url = support.reports_url();
        let label = div()
            .flex()
            .items_center()
            .gap(px(7.))
            .child(self.linux_text("see_reports"))
            .child(icon(cx, "external").size(px(14. * scale)));
        button(cx, ID, label)
            .h_auto()
            .py(px(5.))
            .px(px(9.))
            .rounded(px(10.))
            .border_color(palette(cx).line)
            .flex_shrink_0()
            .text_size(px(13. * scale))
            .font_weight(FontWeight::SEMIBOLD)
            .debug_selector(|| ID.into())
            .track_focus(&self.detail_control(ID, cx))
            .on_key_down(cx.listener({
                let url = url.clone();
                move |_, event: &KeyDownEvent, _, cx| {
                    if ["enter", "space"].contains(&event.keystroke.key.as_str()) {
                        cx.open_url(&url);
                        cx.stop_propagation();
                    }
                }
            }))
            .on_click(move |_, _, cx| cx.open_url(&url))
    }
}

#[cfg(test)]
mod tests {
    use super::{LinuxState, LinuxSupport, Rating, Tier};
    use crate::{
        navigation::{GameTab, Route},
        screens::details::tests::fixture,
        state::Shell,
    };
    use gpui::{Modifiers, TestAppContext};
    use peligames_desktop::game_details::Reports;

    fn answer() -> LinuxSupport {
        LinuxSupport {
            app_id: 10,
            by_name: false,
            native: false,
            deck: Some(Rating::Verified),
            machine: Some(Rating::Playable),
            steamos: Some(true),
            reports: Some(Reports {
                tier: Some(Tier::Gold),
                trending: Some(Tier::Platinum),
                total: 363,
            }),
        }
    }

    #[gpui::test]
    fn the_verdicts_are_beside_the_name_and_the_rest_in_the_overview(cx: &mut TestAppContext) {
        let (root, host) = fixture("linux-support");
        let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
        cx.run_until_parked();
        view.update(cx, |s, cx| {
            s.library_runtime.loaded = true;
            s.preferences.reduce_motion = true;
            s.tab = GameTab::Home;
            s.route = Route::Game(0);
            cx.notify();
        });
        cx.run_until_parked();
        let chips = ["details-linux-proton", "details-linux-library-steam"];
        assert!(chips.iter().all(|chip| cx.debug_bounds(chip).is_none()), "nothing is known yet");

        view.update(cx, |s, cx| {
            s.details_runtime.linux = LinuxState::Known(Some(answer()));
            cx.notify();
        });
        cx.run_until_parked();
        assert!(chips.iter().all(|chip| cx.debug_bounds(chip).is_some()));
        let overview = cx.debug_bounds("details-home-Overview").unwrap();
        cx.simulate_click(overview.center(), Modifiers::default());
        cx.run_until_parked();
        let reports = cx.debug_bounds("details-linux-reports").unwrap();
        cx.simulate_click(reports.center(), Modifiers::default());
        assert_eq!(cx.opened_url().as_deref(), Some("https://www.protondb.com/app/10"));

        // Without an answer there is no verdict, and the overview says why.
        for state in [LinuxState::Known(None), LinuxState::Failed] {
            view.update(cx, |s, cx| {
                s.details_runtime.linux = state;
                cx.notify();
            });
            cx.run_until_parked();
            assert!(chips.iter().all(|chip| cx.debug_bounds(chip).is_none()));
            assert!(cx.debug_bounds("details-linux-card").is_some());
            assert!(cx.debug_bounds("details-linux-reports").is_none());
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
