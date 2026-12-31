//! The end of the form: the button of what was chosen and, in words, what comes next.
use super::{stages::Stage, *};
use crate::widgets::icons::icon_colored;

const WARM: u32 = 0xf97316;

impl Shell {
    pub(super) fn installation_actions(&self, cx: &mut Context<Self>) -> Div {
        let cancel = (self.installation_busy && self.installation_cancel.is_some()).then(|| {
            control(cx, "installation-cancel-action")
                .debug_selector(|| "installation-cancel".into())
                .flex_shrink_0()
                .min_h(px(46.))
                .px(px(18.))
                .rounded(px(13.))
                .child(self.i18n.section("confirm", "cancel"))
                .on_click(cx.listener(|s, _, _, cx| s.cancel_installation(cx)))
        });
        let buttons = div()
            .flex()
            .flex_shrink_0()
            .gap(px(10.))
            .child(self.installation_submit(cx))
            .child(self.stage_place(Stage::Actions));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(14.))
            .pt(px(2.))
            .child(self.lighting(Stage::Actions, 13., buttons, cx))
            .children(cancel)
            .child(
                div()
                    .debug_selector(|| "installation-guide".into())
                    .flex_1()
                    .min_w(px(180.))
                    .text_size(px(12.5 * self.preferences.scale))
                    .text_color(rgb(palette(cx).muted))
                    .child(self.step_text(self.installation_guide(cx))),
            )
    }

    fn installation_guide(&self, cx: &App) -> &'static str {
        let Some(action) = self.installation_layout.action else {
            return "guide_action";
        };
        if self.installation_busy {
            return action.text(["guide_installing", "guide_adding"]);
        }
        match self.installation_answers(cx) {
            1 => action.text(["guide_installer", "guide_program"]),
            2 => "guide_name",
            3 => action.text(["guide_location", "guide_location_add"]),
            4 if self.protons.read(cx).active.is_some() => "guide_proton_coming",
            4 if self.proton_is_missing(cx) => "guide_proton_missing",
            4 => "guide_proton",
            _ => action.text(["guide_install", "guide_add"]),
        }
    }

    fn installation_submit(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let action = self.installation_layout.action;
        let ready = self.installation_ready(cx);
        let warm = Hsla::from(rgb(WARM));
        let ink = if ready { warm } else { rgb(palette(cx).muted).into() };
        let label = match action {
            None => self.step_text("finish"),
            Some(Action::Install) if self.installation_busy => self.entry_text("installerRunning"),
            Some(Action::Add) if self.installation_busy => self.entry_text("adding"),
            Some(Action::Install) => self.i18n.section("installAction", "install"),
            Some(Action::Add) => self.step_text("add"),
        };
        div()
            .id("installation-submit")
            .debug_selector(|| "installation-submit".into())
            .flex_shrink_0()
            .min_w(px(210.))
            .min_h(px(46.))
            .px(px(20.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(9.))
            .rounded(px(13.))
            .border_1()
            .border_color(if ready { warm.opacity(0.5) } else { palette(cx).line.into() })
            .bg(if ready { warm.opacity(0.22) } else { palette(cx).card.into() })
            .text_size(px(14. * self.preferences.scale))
            .font_weight(FontWeight::SEMIBOLD)
            .when(ready, |button| {
                button
                    .cursor_pointer()
                    .tab_index(0)
                    .focus(|style| style.border_color(rgb(palette(cx).accent)))
                    .hover(|style| style.bg(warm.opacity(0.34)))
                    .on_click(cx.listener(|s, _, _, cx| s.submit_installation(cx)))
            })
            .child(icon_colored(action.map_or("check", Action::icon), ink).size(px(19.)))
            .child(label)
    }
}
