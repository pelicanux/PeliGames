//! The dialog: what will be installed and with what, then the three steps, then where it is.
use super::{LauncherStep, LauncherWizardState};
use crate::{
    state::Shell,
    widgets::{
        button, dialog,
        icons::{icon, icon_colored},
        palette,
        pelican_loading::pelican_loading,
        progress_button::progress_button,
        progress_outline::Progress,
        selection::compact_option,
    },
};
use gpui::{prelude::*, *};

const LINE: u32 = 0xffffff14;
const CARD: u32 = 0xffffff0b;

fn card() -> Div {
    div().rounded(px(12.)).border_1().border_color(rgba(LINE)).bg(rgba(CARD))
}

impl Shell {
    pub(in crate::screens) fn launcher_wizard_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let wizard = self.launcher_wizard.as_ref()?;
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let body = if wizard.completed {
            self.wizard_completed(wizard, cx)
        } else if wizard.busy {
            self.wizard_progress(wizard, cx)
        } else if self.wizard_already_installed(wizard) {
            self.wizard_installed(wizard, cx)
        } else {
            self.wizard_choices(wizard, cx)
        };
        let error = wizard.error.clone().map(|error| {
            div()
                .debug_selector(|| "launcher-wizard-error".into())
                .p(px(10.))
                .rounded(px(10.))
                .bg(rgba(0xef44441a))
                .border_1()
                .border_color(rgba(0xef444455))
                .text_size(px(12. * scale))
                .text_color(rgb(if palette(cx).light { 0xb91c1c } else { 0xfca5a5 }))
                .child(error)
        });
        let content = div()
            .id("launcher-wizard-content")
            .relative()
            .max_h(window.viewport_size().height - px(210.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(self.wizard_header(wizard, cx))
            .children(error)
            .child(body);
        let action = self.wizard_action(wizard, cx);
        let dialog = div()
            .id("launcher-wizard-dialog")
            .debug_selector(|| "launcher-wizard-dialog".into())
            .relative()
            .overflow_hidden()
            .w(px(480.))
            .max_w(relative(0.92))
            .p(px(22.))
            .rounded(px(20.))
            .border_1()
            .border_color(colors.line)
            .text_color(rgb(colors.text))
            .track_focus(&wizard.focus)
            .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| cx.stop_propagation()))
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    s.close_launcher_wizard(cx);
                    cx.stop_propagation();
                }
            }))
            .child(wizard.material.layer(colors))
            .child(div().relative().flex().flex_col().gap(px(16.)).child(content).child(action));
        Some(
            div()
                .id("launcher-wizard-backdrop")
                .debug_selector(|| "launcher-wizard-backdrop".into())
                .absolute()
                .top(px(crate::screens::titlebar::height(cx) + 6.))
                .bottom_0()
                .left_0()
                .right_0()
                .occlude()
                .bg(rgba(0x00000090))
                .backdrop_blur(dialog::backdrop_blur(cx))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.close_launcher_wizard(cx);
                        cx.stop_propagation();
                    }),
                )
                .child(dialog)
                .into_any_element(),
        )
    }

    fn wizard_header(&self, wizard: &LauncherWizardState, cx: &mut Context<Self>) -> Div {
        let scale = self.preferences.scale;
        let title = if self.wizard_already_installed(wizard) {
            wizard.recipe.name.clone()
        } else {
            self.wizard_text("title").replace("{{launcher}}", &wizard.recipe.name)
        };
        let drawing = match wizard.recipe.id.as_str() {
            "ea-app" => "ea-app",
            "battle-net" => "battle-net",
            _ => "ubisoft-connect",
        };
        let close = (!wizard.busy).then(|| {
            button(cx, "launcher-wizard-close", icon(cx, "close").size(px(15.)))
                .debug_selector(|| "launcher-wizard-close".into())
                .flex_shrink_0()
                .size(px(30.))
                .p_0()
                .rounded_full()
                .on_click(cx.listener(|s, _, _, cx| s.close_launcher_wizard(cx)))
        });
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                card()
                    .flex_shrink_0()
                    .size(px(44.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(cx, drawing).size(px(24.)).text_color(rgb(palette(cx).text))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(18. * scale))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .children(close)
    }

    fn wizard_note(&self, key: &str, cx: &App) -> Div {
        let scale = self.preferences.scale;
        div()
            .text_size(px(12.5 * scale))
            .line_height(px(19. * scale))
            .text_color(rgb(palette(cx).muted))
            .child(self.wizard_text(key))
    }

    /// What was chosen and the button that changes it.
    fn wizard_row(&self, label: &str, value: Div, change: Stateful<Div>, cx: &App) -> Div {
        let scale = self.preferences.scale;
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(12.))
            .py(px(8.))
            .child(
                div()
                    .flex_shrink_0()
                    .w(px(52. * scale))
                    .text_size(px(12. * scale))
                    .text_color(rgb(palette(cx).muted))
                    .child(self.wizard_text(label)),
            )
            .child(value.flex_1().min_w_0().text_size(px(13. * scale)))
            .child(change.flex_shrink_0().h(px(30.)))
    }

    fn wizard_choices(&self, wizard: &LauncherWizardState, cx: &mut Context<Self>) -> Div {
        let proton = if self.proton_is_missing(cx) {
            div()
                .p(px(12.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(self.wizard_note("proton_missing", cx))
                .child(div().flex().child(self.proton_setup(cx)))
        } else {
            self.wizard_proton(wizard, cx)
        };
        let folder =
            div().debug_selector(|| "launcher-dest-field".into()).child(wizard.destination.clone());
        let change_folder = button(cx, "launcher-browse-folder", self.wizard_text("change"))
            .debug_selector(|| "launcher-browse-folder".into())
            .on_click(cx.listener(|s, _, _, cx| s.pick_launcher_destination(cx)));
        let chosen = card()
            .flex()
            .flex_col()
            .child(proton)
            .child(div().h(px(1.)).bg(rgba(LINE)))
            .child(self.wizard_row("folder", folder, change_folder, cx));
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(self.wizard_note("about", cx))
            .child(chosen)
            .child(self.wizard_options(wizard, cx))
    }

    fn wizard_proton(&self, wizard: &LauncherWizardState, cx: &mut Context<Self>) -> Div {
        let chosen = self
            .installation_runners
            .iter()
            .position(|runner| runner.path == self.installation_proton);
        let name = chosen.map(|index| self.installation_runners[index].display_name());
        let value = div()
            .debug_selector(|| "launcher-wizard-proton".into())
            .flex()
            .items_center()
            .gap(px(8.))
            .child(div().min_w_0().truncate().child(name.unwrap_or_default()))
            .children((chosen == Some(0)).then(|| self.recommended_tag(cx)));
        let change = button(cx, "launcher-change-proton", self.wizard_text("change"))
            .debug_selector(|| "launcher-change-proton".into())
            .on_click(cx.listener(|s, _, _, cx| {
                if let Some(wizard) = s.launcher_wizard.as_mut() {
                    wizard.choosing_proton = !wizard.choosing_proton;
                    cx.notify();
                }
            }));
        let versions = wizard.choosing_proton.then(|| {
            div()
                .id("launcher-wizard-runners")
                .max_h(px(170.))
                .overflow_y_scroll()
                .px(px(8.))
                .pb(px(8.))
                .children(self.installation_runners.iter().enumerate().map(|(index, runner)| {
                    let path = runner.path.clone();
                    let row = div()
                        .id(SharedString::from(format!("launcher-runner-{index}")))
                        .debug_selector(move || format!("launcher-runner-{index}"))
                        .flex()
                        .cursor_pointer();
                    let scale = self.preferences.scale;
                    compact_option(row, runner.display_name(), chosen == Some(index), scale, cx)
                        .children((index == 0).then(|| self.recommended_tag(cx)))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.installation_proton = path.clone();
                            if let Some(wizard) = s.launcher_wizard.as_mut() {
                                wizard.choosing_proton = false;
                            }
                            cx.notify();
                        }))
                }))
        });
        div().child(self.wizard_row("proton", value, change, cx)).children(versions)
    }

    /// What few people need, closed until it is asked for.
    fn wizard_options(&self, wizard: &LauncherWizardState, cx: &mut Context<Self>) -> Div {
        let scale = self.preferences.scale;
        let muted = rgb(palette(cx).muted);
        let open = wizard.options;
        let toggle = div()
            .id("launcher-wizard-options")
            .debug_selector(|| "launcher-wizard-options".into())
            .flex()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .text_size(px(12.5 * scale))
            .text_color(muted)
            .hover(|style| style.text_color(rgb(palette(cx).text)))
            .child(self.wizard_text("options"))
            .child(icon(cx, if open { "chevronUp" } else { "chevronDown" }).size(px(11.)))
            .on_click(cx.listener(|s, _, _, cx| {
                if let Some(wizard) = s.launcher_wizard.as_mut() {
                    wizard.options = !wizard.options;
                    cx.notify();
                }
            }));
        let source = format!("{}: {}", self.wizard_text("source"), wizard.recipe.download.url);
        let dependencies = &wizard.recipe.dependencies;
        let options = open.then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .children(
                    (!dependencies.is_empty()).then(|| self.wizard_note("optional_components", cx)),
                )
                .children(dependencies.iter().enumerate().map(|(index, dependency)| {
                    let checked = wizard.selected_deps.contains(&dependency.verb);
                    self.wizard_dependency(index, &dependency.verb, checked, cx)
                }))
                .child(self.wizard_note("adjustments", cx))
                .child(div().text_size(px(11.5 * scale)).text_color(muted).child(source))
        });
        div().flex().flex_col().gap(px(10.)).child(div().flex().child(toggle)).children(options)
    }

    fn wizard_dependency(
        &self,
        index: usize,
        verb: &str,
        checked: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let mark = div()
            .flex_shrink_0()
            .size(px(18.))
            .rounded(px(5.))
            .border_1()
            .border_color(if checked { accent } else { colors.line.into() })
            .flex()
            .items_center()
            .justify_center()
            .when(checked, |mark| {
                mark.bg(accent).child(icon_colored("check", white()).size(px(12.)))
            });
        let name = verb.to_owned();
        card()
            .id(SharedString::from(format!("launcher-dep-{index}")))
            .debug_selector(move || format!("launcher-dep-{index}"))
            .px(px(10.))
            .py(px(8.))
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(mark)
            .child(
                div().flex_1().min_w_0().text_size(px(12.5 * scale)).child(self.wizard_text(verb)),
            )
            .on_click(cx.listener(move |s, _, _, cx| {
                if let Some(wizard) = s.launcher_wizard.as_mut() {
                    if !wizard.selected_deps.remove(&name) {
                        wizard.selected_deps.insert(name.clone());
                    }
                    cx.notify();
                }
            }))
    }

    fn wizard_progress(&self, wizard: &LauncherWizardState, cx: &App) -> Div {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let still = self.preferences.reduce_motion || colors.performance;
        let (current, note) = match wizard.step {
            LauncherStep::Downloading { .. } => (0, "downloading_note"),
            LauncherStep::Preparing => (1, "preparing_note"),
            LauncherStep::Setup => (2, "setup_note"),
        };
        let steps = ["step_download", "step_prepare", "step_setup"];
        let steps = steps.into_iter().enumerate().map(|(index, key)| {
            let reached = index <= current;
            let bar = div().h(px(3.)).w_full().rounded_full();
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(7.))
                .text_size(px(12. * scale))
                .when(index == current, |step| step.font_weight(FontWeight::SEMIBOLD))
                .text_color(if reached { rgb(colors.text) } else { rgb(colors.muted) })
                .child(bar.bg(if reached { accent } else { rgba(LINE).into() }))
                .child(self.wizard_text(key))
        });
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(16.))
            .child(pelican_loading(cx, px(92.), still))
            .child(div().w_full().flex().gap(px(8.)).children(steps))
            .child(self.wizard_note(note, cx).text_center())
    }

    fn wizard_completed(&self, wizard: &LauncherWizardState, cx: &App) -> Div {
        let done = self.wizard_text("completed").replace("{{launcher}}", &wizard.recipe.name);
        self.wizard_ready(done, "completed_note", cx)
    }

    fn wizard_installed(&self, wizard: &LauncherWizardState, cx: &App) -> Div {
        let text = self.wizard_text("installed").replace("{{launcher}}", &wizard.recipe.name);
        self.wizard_ready(text, "installed_note", cx)
            .debug_selector(|| "launcher-wizard-installed".into())
    }

    /// The launcher is there: the mark, what is said about it and where it is.
    fn wizard_ready(&self, text: String, note: &str, cx: &App) -> Div {
        let accent = Hsla::from(rgb(palette(cx).accent));
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .size(px(56.))
                    .rounded_full()
                    .bg(accent.opacity(0.16))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon_colored("check", accent).size(px(26.))),
            )
            .child(
                div()
                    .text_size(px(15. * self.preferences.scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text),
            )
            .child(self.wizard_note(note, cx).text_center())
    }

    /// The only button that moves things forward, with the progress in it.
    fn wizard_action(&self, wizard: &LauncherWizardState, cx: &mut Context<Self>) -> Div {
        let accent = Hsla::from(rgb(palette(cx).accent));
        let main = |id: &'static str, key: &str, enabled: bool| {
            button(cx, id, self.wizard_text(key))
                .debug_selector(move || id.into())
                .bg(accent.opacity(0.2))
                .border_color(accent.opacity(0.5))
                .font_weight(FontWeight::SEMIBOLD)
                .when(!enabled, |button| button.opacity(0.45).cursor_default())
        };
        let action = if wizard.completed {
            main("launcher-wizard-done", "open_library", true)
                .on_click(cx.listener(|s, _, _, cx| s.finish_launcher_wizard(cx)))
        } else if wizard.busy {
            let label = match (wizard.cancelling, wizard.stopping) {
                (true, _) => self.wizard_text("cancelling"),
                (_, true) => self.wizard_text("cancel_installation"),
                _ => wizard.transfer.text(self.preferences.language.starts_with("pt")),
            };
            let still = self.preferences.reduce_motion || palette(cx).performance;
            let unknown = Progress::Unknown { since: self.animation_epoch };
            let line = wizard.transfer.line().unwrap_or(unknown);
            progress_button(cx, "launcher-wizard-cancel", label, line, still)
                .cursor_pointer()
                .on_hover(cx.listener(|s, over: &bool, _, cx| {
                    if let Some(wizard) = s.launcher_wizard.as_mut() {
                        wizard.stopping = *over;
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(|s, _, _, cx| s.cancel_launcher_install(cx)))
        } else if self.wizard_already_installed(wizard) {
            let id = wizard.recipe.id.clone();
            main("launcher-wizard-open", "open", true)
                .on_click(cx.listener(move |s, _, _, cx| s.open_installed_launcher(&id, cx)))
        } else {
            let ready = self.launcher_wizard_ready(wizard, cx);
            let key = if wizard.error.is_some() { "try_again" } else { "download_and_install" };
            main("launcher-wizard-install", key, ready).when(ready, |button| {
                button.on_click(cx.listener(|s, _, _, cx| s.start_launcher_install(cx)))
            })
        };
        let another = self.wizard_already_installed(wizard).then(|| {
            button(cx, "launcher-wizard-another", self.wizard_text("install_another"))
                .debug_selector(|| "launcher-wizard-another".into())
                .on_click(cx.listener(|s, _, _, cx| s.install_another_launcher(cx)))
        });
        let size = px(13.5 * self.preferences.scale);
        div()
            .flex()
            .flex_shrink_0()
            .gap(px(8.))
            .children(another.map(|button| button.h(px(42.)).text_size(size)))
            .child(action.flex_1().h(px(42.)).text_size(size))
    }
}
