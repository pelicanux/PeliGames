//! AppImageInstallPrompt.tsx: asked when the launcher opens from an AppImage that is not
//! installed. It tells what installing adds and what keeps working without it.
use super::{Event, Integration};
use crate::{
    i18n::Translations,
    screens::titlebar,
    widgets::{dialog::modern::Look, icons::icon, toggle, typography},
};
use gpui::{prelude::*, *};

const SECTION: &str = "ui-app-image-install-prompt";
const INSTALLED: [&str; 4] = [
    "an_application_menu_entry_and_the_peligames_terminal_command",
    "updates_through_the_launcher_wherever_the_file_was_downloaded_game_shortcuts_keep_workin",
    "prepare_and_format_drives_with_a_single_password_prompt",
    "browser_links_and_add_on_components_that_need_a_password_work",
];
const LOOSE: [&str; 4] = [
    "no_application_menu_entry",
    "drives_the_password_is_asked_at_every_step",
    "moving_or_deleting_the_appimage_file_breaks_game_shortcuts",
    "browser_links_and_add_on_components_that_need_a_password_do_not_work",
];

#[derive(Default)]
pub(super) struct Prompt {
    pub(super) remember: bool,
}

impl Integration {
    /// Asks whether to install, when there is something to install.
    pub(crate) fn ask(&mut self, cx: &mut Context<Self>) {
        if self.offer().is_some() {
            self.error = None;
            self.prompt = Some(Prompt::default());
            cx.notify();
        }
    }

    fn close_prompt(&mut self, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        if self.prompt.take().is_some_and(|prompt| prompt.remember) {
            cx.emit(Event::Dismissed);
        }
        cx.notify();
    }

    pub(super) fn prompt_dialog(
        &self,
        i18n: &Translations,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let look = Look::of(px(titlebar::HEIGHT), cx);
        let text = |key: &str| i18n.section(SECTION, key);
        let idle = !self.busy();
        let remember = self.prompt.as_ref().is_some_and(|prompt| prompt.remember);
        if !self.focus.contains_focused(window, cx) {
            self.focus.focus(window);
        }
        self.controls.begin();

        let header = look
            .header()
            .child(icon(cx, "download").size(px(20.)).text_color(look.text))
            .child(
                look.text(18.4, 1.3)
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight(650.))
                    .child(text("install_peligames_2")),
            )
            .child(
                self.controls.add(
                    "appimage-prompt-close",
                    div()
                        .id("appimage-prompt-close")
                        .size(px(30.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .hover(look.button_hover())
                        .child(icon(cx, "close").size(px(14.))),
                    15.,
                    idle,
                    window,
                    cx,
                    |this, _, cx| this.close_prompt(cx),
                ),
            );
        let column = |title, items: [&str; 4], border: Hsla| {
            look.text(12., 1.5)
                .flex_1()
                .min_w_0()
                .px(px(14.))
                .py(px(12.))
                .rounded(px(14.))
                .border_1()
                .border_color(border)
                .bg(look.card)
                .child(
                    look.text(14., 1.5)
                        .mb(px(8.))
                        .font_weight(FontWeight::BOLD)
                        .child(text(title)),
                )
                .child(div().flex().flex_col().gap(px(6.)).children(items.map(|item| {
                    div()
                        .flex()
                        .child(div().w(px(18.)).flex_shrink_0().text_center().child("•"))
                        .child(div().flex_1().min_w_0().child(text(item)))
                })))
        };
        let body = div()
            .id("appimage-prompt-body")
            .min_h_0()
            .overflow_y_scroll()
            .px(px(24.))
            .py(px(20.))
            .child(
                look.text(13., 1.6)
                    .mb(px(14.))
                    .text_color(look.muted)
                    .child(text("you_are_running_peligames_straight_from_the_appimage_file_it_works_this_way_but_installi")),
            )
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .child(column("installed", INSTALLED, look.line.into()))
                    .child(column("appimage_only", LOOSE, rgba(0xef44442e).into())),
            )
            .child(
                look.text(12.8, 1.5)
                    .mt(px(12.))
                    .flex()
                    .flex_wrap()
                    .gap(px(5.))
                    .text_color(look.muted)
                    .child(text("destination"))
                    .child(
                        div()
                            .min_w_0()
                            .font_family(typography::CODE)
                            .child(self.offer().unwrap_or_default().to_owned()),
                    ),
            )
            .child(
                self.controls.add(
                    "appimage-prompt-remember",
                    look.text(12., 1.5)
                        .id("appimage-prompt-remember")
                        .mt(px(14.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_color(look.muted)
                        .child(toggle::checkbox(cx, remember))
                        .child(text("don_t_ask_again_you_can_install_later_in_settings")),
                    8.,
                    idle,
                    window,
                    cx,
                    |this, _, cx| {
                        if let Some(prompt) = &mut this.prompt {
                            prompt.remember = !prompt.remember;
                            cx.notify();
                        }
                    },
                ),
            )
            .children(self.error().map(|error| look.error(error.into())));
        let button = |id, primary, label, act: fn(&mut Self, &mut Context<Self>), cx: &mut Context<Self>| {
            self.controls.add(
                id,
                look.button(id, primary)
                    .when(idle, |d| d.hover(look.button_hover()))
                    .child(label),
                11.,
                idle,
                window,
                cx,
                move |this, _, cx| act(this, cx),
            )
        };
        let install = text(if idle { "install_now" } else { "installing" });
        let footer = look
            .footer()
            .justify_end()
            .child(button(
                "appimage-prompt-skip",
                false,
                text("continue_without_installing"),
                Self::close_prompt,
                cx,
            ))
            .child(button("appimage-prompt-install", true, install, Self::install, cx));
        let dialog = look
            .dialog("appimage-prompt", px(640.), window)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => this.close_prompt(cx),
                    "tab" => {
                        this.controls.cycle(event.keystroke.modifiers.shift, window, cx);
                        cx.notify();
                    }
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, _| this.controls.hide_focus()))
            .child(header)
            .child(body)
            .child(footer);
        look.overlay("appimage-prompt-overlay", dialog, cx)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{INSTALLED, LOOSE, SECTION};
    use crate::i18n::Translations;

    #[test]
    fn every_reason_to_install_is_translated() {
        for language in ["pt-BR", "en"] {
            let i18n = Translations::new(language);
            for key in INSTALLED.into_iter().chain(LOOSE) {
                assert_ne!(i18n.section(SECTION, key), key, "{language}");
            }
        }
    }
}
