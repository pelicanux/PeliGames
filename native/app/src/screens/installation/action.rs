//! The first question: whether the file installs the game or already is the game.
use super::{program::Match, stages::Stage, *};
use crate::widgets::icons::icon_colored;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Install,
    Add,
}

impl Action {
    pub(super) const ALL: [Self; 2] = [Self::Install, Self::Add];

    pub(super) fn other(self) -> Self {
        match self {
            Self::Install => Self::Add,
            Self::Add => Self::Install,
        }
    }

    pub(super) fn icon(self) -> &'static str {
        match self {
            Self::Install => "entry-download",
            Self::Add => "plusCircle",
        }
    }

    pub(super) fn text(self, [install, add]: [&'static str; 2]) -> &'static str {
        match self {
            Self::Install => install,
            Self::Add => add,
        }
    }
}

impl Shell {
    pub(crate) fn choose_installation(&mut self, action: Action, cx: &mut Context<Self>) {
        self.installation_layout.action = Some(action);
        cx.notify();
    }

    /// One of the texts of the options, or `neutral` before the choice.
    pub(super) fn action_text(
        &self,
        neutral: &'static str,
        options: [&'static str; 2],
    ) -> &'static str {
        self.installation_layout.action.map_or(neutral, |action| action.text(options))
    }

    /// The question until there is an answer, then the answer, then the name of the game.
    pub(super) fn installation_title(&self, cx: &App) -> String {
        let name = self.game_name.read(cx).content.trim().to_owned();
        match self.installation_layout.action {
            _ if !name.is_empty() => name,
            None => self.step_text("title"),
            Some(action) => self.step_text(action.text(["title_install", "title_add"])),
        }
    }

    pub(super) fn action_stage(&self, cx: &mut Context<Self>) -> Div {
        let scale = self.preferences.scale;
        let chosen = self.installation_layout.action;
        let (accent, muted) = (Hsla::from(rgb(palette(cx).accent)), rgb(palette(cx).muted));
        let options = Action::ALL.map(|action| {
            let on = chosen == Some(action);
            let selector = action.text(["installation-choose-install", "installation-choose-add"]);
            let ink = if on || chosen.is_none() { accent } else { muted.into() };
            control(cx, selector)
                .debug_selector(move || selector.into())
                .flex_1()
                .min_w(px(210.))
                .h_auto()
                .justify_start()
                .gap(px(11.))
                .px(px(13.))
                .py(px(10.))
                .rounded(px(13.))
                .bg(if on { accent.opacity(0.17) } else { palette(cx).card.into() })
                .border_color(match (on, chosen) {
                    (true, _) => accent.opacity(0.75),
                    (_, None) => accent.opacity(0.4),
                    _ => palette(cx).line.into(),
                })
                .when(chosen.is_some() && !on, |option| option.opacity(0.6))
                .child(icon_colored(action.icon(), ink).size(px(22.)).flex_shrink_0())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(14. * scale))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(
                                    self.step_text(action.text(["choose_install", "choose_add"])),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(12. * scale))
                                .text_color(muted)
                                .truncate()
                                .child(self.step_text(action.text(["install_hint", "add_hint"]))),
                        ),
                )
                .on_click(cx.listener(move |s, _, _, cx| s.choose_installation(action, cx)))
        });
        let row = div().flex().flex_wrap().gap(px(12.)).children(options);
        self.lighting(Stage::Action, 13., row.child(self.stage_place(Stage::Action)), cx)
    }

    /// When the file is of the other option, says so and offers to change.
    pub(super) fn action_warning(&self, cx: &mut Context<Self>) -> Option<Div> {
        let action = self.installation_layout.action?;
        let matched = self.installation_program.matches(action);
        if matched == Match::Fits {
            return None;
        }
        let other = action.other();
        let warm = Hsla::from(rgb(0xfbbf24));
        let scale = self.preferences.scale;
        Some(
            div()
                .debug_selector(|| "installation-mismatch".into())
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(10.))
                .px(px(11.))
                .py(px(8.))
                .rounded(px(10.))
                .border_1()
                .border_color(warm.opacity(0.35))
                .bg(warm.opacity(0.08))
                .text_size(px(12.5 * scale))
                .child(div().flex_1().min_w(px(200.)).child(
                    self.step_text(action.text(["looks_installed", "looks_like_installer"])),
                ))
                .child(
                    control(cx, "installation-switch")
                        .debug_selector(|| "installation-switch".into())
                        .flex_shrink_0()
                        .border_color(warm.opacity(0.5))
                        .bg(warm.opacity(0.16))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.step_text(other.text(["switch_to_install", "switch_to_add"])))
                        .on_click(cx.listener(move |s, _, _, cx| s.choose_installation(other, cx))),
                ),
        )
    }
}
