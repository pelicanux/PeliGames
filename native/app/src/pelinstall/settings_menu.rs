//! InstallerSettingsMenu: language and scale, shared with the launcher.
use super::{Assistant, look::Look};
use crate::{
    i18n::Translations,
    widgets::{
        hint, icons,
        selection::{anchor_tracker, bounded_dropdown_layout, compact_option, compact_surface},
        theme,
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::preferences::{Preferences, system_language};
use std::{cell::Cell, rc::Rc};

const MARGIN: f32 = 8.;
const LANGUAGES: [&str; 3] = ["auto", "pt-BR", "en"];

#[derive(Default)]
pub(super) struct Menu {
    open: bool,
    languages_open: bool,
    trigger: Rc<Cell<Bounds<Pixels>>>,
    language: Rc<Cell<Bounds<Pixels>>>,
    height: Rc<Cell<Bounds<Pixels>>>,
}

impl Menu {
    pub fn close(&mut self) -> bool {
        if std::mem::take(&mut self.languages_open) {
            return true;
        }
        std::mem::take(&mut self.open)
    }
}

impl Assistant {
    pub(super) fn settings_button(&self, look: Look, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.settings.open;
        let label = self
            .i18n
            .section("ui-installer-settings-menu", "installer_settings");
        look.control(div().id("installer-settings"), false, 1.)
            .debug_selector(|| "installer-settings".into())
            .relative()
            .size(px(32.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(10.))
            .border_1()
            .border_color(transparent_black())
            .when(open, |button| button.bg(rgba(0xffffff1a)))
            .hover(|button| button.bg(rgba(0xffffff1a)))
            .tooltip(hint::label(label))
            .child(
                icons::icon_colored(
                    "menu-settings",
                    rgb(if open { look.accent_high } else { 0x94a3b8 }),
                )
                .size(px(16.)),
            )
            .child(anchor_tracker(self.settings.trigger.clone()))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|assistant, _, _, cx| {
                assistant.settings.languages_open = false;
                assistant.settings.open ^= true;
                cx.notify();
            }))
    }

    /// Reads the file again, as the launcher may have changed other choices meanwhile.
    pub(super) fn change_preferences(
        &mut self,
        change: impl FnOnce(&mut Preferences),
        cx: &mut Context<Self>,
    ) {
        let saved = self.services.preferences().and_then(|mut preferences| {
            change(&mut preferences);
            self.services.save_preferences(&preferences)?;
            Ok(preferences)
        });
        match saved {
            Ok(preferences) => {
                self.preferences = preferences;
                self.i18n = Translations::new(&self.preferences.language);
                theme::install(&self.preferences, cx);
                let scale = self.preferences.scale;
                for (input, placeholder) in [
                    (&self.name, self.text("enter_a_name")),
                    (&self.directory, String::new()),
                    (&self.proton.query, self.text("search_version")),
                ] {
                    input.update(cx, |input, cx| {
                        input.compact_font_size = 14. * scale;
                        input.set_placeholder(placeholder, cx);
                        cx.notify();
                    });
                }
            }
            Err(error) => self.error = Some(error),
        }
        cx.notify();
    }

    fn language_label(&self, language: &str) -> String {
        match language {
            "auto" => self.i18n.section("localization", "automatic"),
            "pt-BR" => "Português (Brasil)".into(),
            _ => "English".into(),
        }
    }

    pub(super) fn settings_layer(
        &self,
        look: Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.settings.open {
            return None;
        }
        let viewport = window.viewport_size();
        let (window_width, window_height) =
            (f32::from(viewport.width), f32::from(viewport.height));
        let trigger = self.settings.trigger.get();
        let width = (260. * look.scale).min(window_width - MARGIN * 2.).max(0.);
        let height = f32::from(self.settings.height.get().size.height);
        // Keep the recovery controls inside the window, even after scaling or resizing.
        let left = f32::from(trigger.left())
            .min(window_width - width - MARGIN)
            .max(MARGIN);
        let top = (f32::from(trigger.bottom()) + MARGIN)
            .min(window_height - height - MARGIN)
            .max(MARGIN);
        let current = self
            .preferences
            .language_selection
            .as_deref()
            .unwrap_or(&self.preferences.language);
        let control = move |control: Stateful<Div>, disabled: bool| {
            look.control(control, disabled, 0.4)
                .h(look.rem(2.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(10.))
                .border_1()
                .border_color(rgba(0xa0b1cc2e))
                .bg(rgba(0xa0b1cc14))
                .when(!disabled, |control| {
                    control.hover(move |control| control.bg(look.accent(0.13)))
                })
        };
        let languages_open = self.settings.languages_open;
        let language = control(div().id("installer-language"), false)
            .debug_selector(|| "installer-language".into())
            .relative()
            .px(px(8.))
            .gap(px(8.))
            .text_size(look.rem(0.75))
            .child(self.language_label(current))
            .child(div().text_size(look.rem(0.625)).child("▼"))
            .child(anchor_tracker(self.settings.language.clone()))
            .on_click(cx.listener(|assistant, _, _, cx| {
                assistant.settings.languages_open ^= true;
                cx.notify();
            }));
        let scale = self.preferences.scale;
        let step = |id: &'static str, sign: &'static str, change: f32, disabled: bool| {
            control(div().id(id), disabled)
                .debug_selector(move || id.into())
                .w(look.rem(2.))
                .text_size(look.rem(1.))
                .child(sign)
                .when(!disabled, |button| {
                    button.on_click(cx.listener(move |assistant, _, _, cx| {
                        assistant.change_preferences(
                            |preferences| {
                                let tenths = (preferences.scale + change) * 10.;
                                preferences.scale = tenths.round().clamp(6., 15.) / 10.;
                            },
                            cx,
                        );
                    }))
                })
        };
        let smaller = step("installer-scale-minus", "−", -0.1, scale <= 0.6);
        let larger = step("installer-scale-plus", "+", 0.1, scale >= 1.5);
        let panel = div()
            .id("installer-settings-menu")
            .debug_selector(|| "installer-settings-menu".into())
            .occlude()
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(width))
            .max_h(px((window_height - MARGIN * 2.).max(0.)))
            .overflow_y_scroll()
            .p(look.rem(0.5))
            .rounded(px(18.))
            .border_1()
            .border_color(look.accent(0.3))
            .bg(look.window)
            .text_size(look.rem(0.8125))
            .line_height(relative(1.4))
            .child(anchor_tracker(self.settings.height.clone()))
            .child(
                div()
                    .px(look.rem(0.625))
                    .py(look.rem(0.5))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                icons::icon_colored("interface-language", rgb(look.accent))
                                    .size(look.rem(1.125)),
                            )
                            .child(self.i18n.section("settings", "language")),
                    )
                    .child(language),
            )
            .child(
                div()
                    .mt(look.rem(0.25))
                    .p(look.rem(0.625))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .border_t_1()
                    .border_color(rgba(0xa0b1cc21))
                    .child(self.i18n.section("settings", "scale"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(look.rem(0.5))
                            .child(smaller)
                            .child(format!("{:.0}%", scale * 100.))
                            .child(larger),
                    ),
            )
            .on_mouse_down_out(cx.listener(|assistant, _, _, cx| {
                // The list of languages opens over this menu and closes first.
                if !assistant.settings.languages_open {
                    assistant.settings.close();
                    cx.notify();
                }
            }));
        let languages = languages_open.then(|| {
            let layout =
                bounded_dropdown_layout(self.settings.language.get(), viewport, 160., 150.);
            compact_surface(cx, "installer-languages".into(), layout.width)
                .absolute()
                .left(px(layout.left))
                .max_h(px(layout.max_height))
                .map(|menu| {
                    if layout.opens_below {
                        menu.top(px(layout.top))
                    } else {
                        menu.bottom(px(layout.bottom))
                    }
                })
                .overflow_y_scroll()
                .children(LANGUAGES.map(|language| {
                    compact_option(
                        div()
                            .id(language)
                            .debug_selector(move || format!("installer-language-{language}"))
                            .flex()
                            .flex_shrink_0()
                            .focusable()
                            .tab_index(0)
                            .cursor_pointer(),
                        self.language_label(language),
                        current == language,
                        look.scale,
                        cx,
                    )
                    .on_click(cx.listener(move |assistant, _, window, cx| {
                        // The option leaves the window together with its focus.
                        window.focus(&assistant.focus);
                        assistant.settings.languages_open = false;
                        assistant.change_preferences(
                            |preferences| {
                                preferences.language_selection = Some(language.into());
                                preferences.language = match language {
                                    "auto" => system_language(),
                                    language => language.into(),
                                };
                            },
                            cx,
                        );
                    }))
                }))
                .on_mouse_down_out(cx.listener(|assistant, _, _, cx| {
                    assistant.settings.languages_open = false;
                    cx.notify();
                }))
        });
        Some(
            div()
                .absolute()
                .inset_0()
                .child(panel)
                .children(languages)
                .into_any_element(),
        )
    }
}
