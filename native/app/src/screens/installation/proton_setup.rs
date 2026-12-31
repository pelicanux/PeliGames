//! Who has no Proton gets one from here: a button that downloads the suggested one, and the page of
//! Protons for who prefers another.
use super::{fields::frame, *};
use crate::{
    navigation::{NavDestination, SettingsPage},
    screens::protons::Message,
    widgets::{
        button,
        icons::icon_colored,
        progress_button::progress_button,
        progress_outline::Progress,
        selection::{anchor_tracker, compact_option},
    },
};
use peligames_desktop::{installation::InstalledProton, proton::Family};

const SUGGESTED: Family = Family::GeProton;
const HEIGHT: f32 = 38.;

impl Shell {
    /// Keeps what was chosen while it is installed; otherwise the first one, which is the
    /// suggested, comes chosen.
    pub(in crate::screens) fn know_installation_runners(&mut self, runners: Vec<InstalledProton>) {
        let kept = runners.iter().any(|runner| runner.path == self.installation_proton);
        if !kept && !self.installation_busy {
            self.installation_proton =
                runners.first().map(|runner| runner.path.clone()).unwrap_or_default();
        }
        self.installation_runners = runners;
        self.installation_layout.runners_known = true;
    }

    /// Whether the computer has no Proton, or the first one is still coming.
    pub(in crate::screens) fn proton_is_missing(&self, cx: &App) -> bool {
        self.installation_runners.is_empty()
            && (self.installation_layout.runners_known || self.protons.read(cx).active.is_some())
    }

    /// Goes to the page of Protons without losing what was filled here.
    pub(super) fn visit_proton_page(&mut self, cx: &mut Context<Self>) {
        self.installation_proton_open = false;
        self.installation_layout.away = true;
        self.activate_navigation(NavDestination::Settings(SettingsPage::Protons), cx);
        self.installation_layout.away = self.route != Route::Install;
        cx.notify();
    }

    pub(in crate::screens) fn recommended_tag(&self, cx: &App) -> Div {
        let accent = Hsla::from(rgb(palette(cx).accent));
        div()
            .flex_shrink_0()
            .px(px(7.))
            .py(px(1.))
            .rounded_full()
            .bg(accent.opacity(0.16))
            .text_size(px(10.5 * self.preferences.scale))
            .text_color(accent)
            .child(self.step_text("recommended"))
    }

    /// Downloads the suggested Proton, with its progress in the same place, and why it failed.
    pub(in crate::screens) fn proton_setup(&self, cx: &mut Context<Self>) -> Div {
        let scale = self.preferences.scale;
        let manager = self.protons.read(cx);
        let action = if manager.active.is_some() {
            let text = |key| self.i18n.section("runners", key);
            let label = match (manager.cancelling, manager.stopping) {
                (true, _) => text("cancelling"),
                (_, true) => text("cancel"),
                _ => manager.transfer.text(self.preferences.language.starts_with("pt")),
            };
            let line = manager
                .transfer
                .line()
                .unwrap_or(Progress::Unknown { since: self.animation_epoch });
            let still = self.preferences.reduce_motion || palette(cx).performance;
            progress_button(cx, "proton-setup-progress", label, line, still)
                .cursor_pointer()
                .on_hover(cx.listener(|s, over: &bool, _, cx| {
                    s.protons.update(cx, |manager, cx| {
                        manager.stopping = *over;
                        cx.notify();
                    })
                }))
                .on_click(cx.listener(|s, _, _, cx| {
                    s.protons.update(cx, |manager, cx| manager.cancel_download(cx))
                }))
        } else {
            let accent = Hsla::from(rgb(palette(cx).accent));
            let drawing = icon_colored("runner-download", accent).size(px(16.)).flex_shrink_0();
            button(cx, "proton-setup", drawing)
                .debug_selector(|| "proton-setup".into())
                .tab_index(0)
                .focus(|style| style.border_color(accent))
                .bg(accent.opacity(0.18))
                .border_color(accent.opacity(0.45))
                .font_weight(FontWeight::SEMIBOLD)
                .child(div().min_w_0().truncate().child(self.step_text("proton_setup")))
                .on_click(cx.listener(|s, _, _, cx| {
                    s.protons.update(cx, |manager, cx| manager.set_up_proton(SUGGESTED, cx))
                }))
        };
        let message =
            &self.protons.read(cx).cards[crate::screens::protons::index(SUGGESTED)].message;
        let error = match message {
            Some(Message::Error(error)) => Some(error.clone()),
            _ => None,
        };
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(action.w_full().h(px(HEIGHT)).text_size(px(12.5 * scale)))
            .children(error.map(|error| {
                div()
                    .debug_selector(|| "proton-setup-error".into())
                    .text_size(px(12. * scale))
                    .text_color(rgb(0xf87171))
                    .child(error)
            }))
    }

    /// What takes the place of the list in the form.
    pub(super) fn proton_setup_field(&self, cx: &mut Context<Self>) -> Div {
        let more = frame(cx)
            .id("installation-proton")
            .debug_selector(|| "installation-proton".into())
            .tab_index(0)
            .focus(|style| style.border_color(rgb(palette(cx).accent)))
            .w(px(HEIGHT))
            .h(px(HEIGHT))
            .flex_shrink_0()
            .p_0()
            .justify_center()
            .cursor_pointer()
            .child(anchor_tracker(self.installation_layout.proton_anchor.clone()))
            .child(icon(cx, "chevronDown").size(px(12.)))
            .on_click(cx.listener(|s, _, window, cx| s.toggle_proton_list(window, cx)));
        div().flex().items_start().gap(px(8.)).child(self.proton_setup(cx)).child(more)
    }

    /// The list of who has nothing to list.
    pub(super) fn proton_alternatives(&self, cx: &mut Context<Self>) -> Div {
        let scale = self.preferences.scale;
        let focus = Hsla::from(rgb(palette(cx).accent)).opacity(0.22);
        let note = div()
            .p(px(8.))
            .text_size(px(12. * scale))
            .text_color(rgb(palette(cx).muted))
            .child(self.step_text("proton_none"));
        let steam = (!self.preferences.scan_steam_protons).then_some((
            "installation-proton-steam",
            "library-steam",
            "proton_steam",
        ));
        let others = ("installation-proton-others", "settings", "proton_others");
        let rows = steam.into_iter().chain([others]).map(|(id, drawing, label)| {
            let row = div()
                .id(id)
                .debug_selector(move || id.into())
                .tab_index(0)
                .focus(|row| row.bg(focus))
                .flex()
                .cursor_pointer()
                .child(icon(cx, drawing).size(px(16.)).flex_shrink_0());
            compact_option(row, self.step_text(label), false, scale, cx)
                .on_click(cx.listener(|s, _, _, cx| s.visit_proton_page(cx)))
        });
        div().w_full().flex().flex_col().child(note).children(rows)
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        navigation::Route,
        screens::{
            appimage::tests::{Computer, click, launcher},
            installation::Action,
        },
    };
    use gpui::{TestAppContext, px, size};
    use peligames_desktop::installation::InstalledProton;

    #[gpui::test]
    fn who_has_no_proton_is_offered_one_and_keeps_what_was_filled(cx: &mut TestAppContext) {
        let (profile, shell, _, cx) = launcher("proton-setup", Computer::default(), cx);
        let program = profile.path().join("Game.exe");
        std::fs::write(&program, b"MZ").unwrap();
        cx.simulate_resize(size(px(1280.), px(900.)));
        shell.update(cx, |shell, cx| {
            shell.preferences.scan_steam_protons = false;
            shell.route = Route::Install;
            shell.choose_installation(Action::Add, cx);
            shell
                .game_path
                .update(cx, |i, cx| i.set_content(program.to_string_lossy().into_owned(), cx));
            shell.game_name.update(cx, |i, cx| i.set_content("Game".into(), cx));
            shell.game_directory.update(cx, |i, cx| i.set_content("/games/Game".into(), cx));
            shell.know_installation_runners(Vec::new());
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("proton-setup").is_some());

        click(cx, "installation-proton");
        assert!(cx.debug_bounds("installation-proton-steam").is_some());
        click(cx, "installation-proton-others");
        shell.update(cx, |shell, _| {
            assert!(shell.route == Route::Settings, "nothing asks to throw the form away");
        });
        click(cx, "protons-back");
        shell.update(cx, |shell, cx| {
            assert!(shell.route == Route::Install);
            assert_eq!(shell.installation_layout.action, Some(Action::Add));
            assert_eq!(shell.game_name.read(cx).content.as_ref(), "Game");
            assert!(!shell.installation_layout.is_away());

            let proton = |name: &str| InstalledProton {
                name: name.into(),
                path: format!("/{name}"),
                managed_by_peligames: true,
            };
            shell.know_installation_runners(vec![proton("GE"), proton("Other")]);
            assert_eq!(shell.installation_proton, "/GE", "the suggested one comes chosen");
            shell.installation_proton = "/Other".into();
            shell.know_installation_runners(vec![proton("GE"), proton("Other")]);
            assert_eq!(shell.installation_proton, "/Other");
            shell.know_installation_runners(vec![proton("GE")]);
            assert_eq!(shell.installation_proton, "/GE", "the chosen one was removed");
        });
    }
}
