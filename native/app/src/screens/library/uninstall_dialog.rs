//! PrefixUninstallModal: what leaves the disk together with a library entry. The library of the
//! launcher and the installer show the same dialog over their own state.
use crate::{
    i18n::Translations,
    widgets::{icons, palette},
};
use gpui::{prelude::*, *};
use peligames_desktop::uninstall::UninstallOptions;

pub struct Modal {
    pub path: String,
    pub name: String,
    pub prefix: String,
    pub remove_prefix: bool,
    pub remove_settings: bool,
    pub remove_only: bool,
    /// The game is uninstalled in its launcher: nothing else to choose here.
    pub library_only: bool,
    pub busy: bool,
    pub error: Option<String>,
    pub focus: FocusHandle,
    pub return_focus: Option<FocusHandle>,
    pub material: crate::widgets::dialog::Material,
}

impl Modal {
    pub fn new(
        path: String,
        name: String,
        prefix: String,
        focus: FocusHandle,
        return_focus: Option<FocusHandle>,
    ) -> Self {
        Self {
            path,
            name,
            prefix,
            remove_prefix: false,
            remove_settings: false,
            remove_only: false,
            library_only: false,
            busy: false,
            error: None,
            focus,
            return_focus,
            material: Default::default(),
        }
    }

    pub fn library_only(mut self, library_only: bool) -> Self {
        self.library_only = library_only;
        self.remove_only = library_only;
        self
    }

    pub fn effective_prefix(&self) -> bool {
        !self.remove_only && self.remove_prefix
    }

    pub fn effective_settings(&self) -> bool {
        !self.remove_only && self.remove_settings
    }

    pub fn can_confirm(&self) -> bool {
        !self.busy && (self.remove_only || self.remove_prefix || self.remove_settings)
    }

    pub fn options(&self) -> UninstallOptions {
        UninstallOptions {
            remove_prefix: self.remove_prefix,
            remove_settings: self.remove_settings,
        }
    }
}

/// How the dialog reaches the view that owns it.
pub struct Host<S> {
    pub modal: fn(&mut S) -> Option<&mut Modal>,
    pub close: fn(&mut S, &mut Window, &mut Context<S>),
    pub confirm: fn(&mut S, &mut Window, &mut Context<S>),
}
impl<S> Clone for Host<S> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<S> Copy for Host<S> {}

/// `finishing_library_work` holds the confirmation until the library stops changing.
pub fn layer<S: 'static>(
    modal: &Modal,
    i18n: &Translations,
    scale: f32,
    finishing_library_work: bool,
    host: Host<S>,
    window: &mut Window,
    cx: &mut Context<S>,
) -> AnyElement {
    let colors = palette(cx);
    let busy = modal.busy;
    let remove_only = modal.remove_only;
    let eff_prefix = modal.effective_prefix();
    let eff_settings = modal.effective_settings();

    let can_confirm = modal.can_confirm() && !finishing_library_work;
    let t = |key: &str| i18n.section("ui-prefix-uninstall-modal", key);
    let accent = Hsla::from(rgb(colors.accent));

    let summary = if modal.library_only {
        t("launcher_game_leaves_the_library")
    } else if remove_only {
        t(
            "only_this_entry_leaves_the_library_game_files_prefix_saves_settings_logs_and_shortcuts_s",
        )
    } else if eff_prefix {
        t("the_prefix_will_be_permanently_deleted_with_the_game_programs_and_saves_inside_it")
    } else {
        t("the_prefix_and_the_game_stay_on_disk_they_only_leave_the_library")
    };

    let summary = if remove_only {
        summary
    } else {
        format!(
            "{summary} {}",
            t(
                "all_games_using_this_prefix_leave_the_library_with_their_shortcuts_complete_cleanup_incl"
            )
        )
    };

    let confirm_label = if busy {
        t("uninstalling")
    } else if finishing_library_work {
        t("finishing_library_work")
    } else if remove_only || !eff_prefix && !eff_settings {
        t("remove_from_library")
    } else if eff_prefix && eff_settings {
        t("uninstall_everything")
    } else {
        t("uninstall_2")
    };

    let option_card = |id: &'static str,
                       checked: bool,
                       disabled: bool,
                       title: String,
                       subtitle: String,
                       toggle: fn(&mut Modal),
                       cx: &mut Context<S>| {
        let toggle = move |s: &mut S, cx: &mut Context<S>| {
            if let Some(modal) = (host.modal)(s) {
                toggle(modal);
                cx.notify();
            }
        };
        div()
            .id(id)
            .debug_selector(move || id.to_string())
            .p(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(if checked {
                accent.opacity(0.55)
            } else {
                rgba(0xa0b1cc2e).into()
            })
            .when(checked, |d| d.bg(accent.opacity(0.08)))
            .flex()
            .items_start()
            .gap(px(12.))
            .when(disabled, |d| d.opacity(0.5))
            .when(!disabled, |d| {
                d.focusable()
                    .tab_index(0)
                    .cursor_pointer()
                    .focus(|d| d.border_color(accent))
                    .on_click(cx.listener(move |s, _, _, cx| toggle(s, cx)))
                    .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, cx| {
                        if matches!(event.keystroke.key.as_str(), "space" | "enter") {
                            toggle(s, cx);
                            cx.stop_propagation();
                        }
                    }))
            })
            .child(
                div()
                    .mt(px(2.))
                    .size(px(18.))
                    .flex_shrink_0()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(if checked {
                        rgb(colors.accent)
                    } else {
                        rgb(colors.muted)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(checked, |d| {
                        d.bg(accent).child(
                            icons::icon_colored("interface-check", rgb(0x08101c)).size(px(14.)),
                        )
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(13. * scale))
                            .line_height(px(18. * scale))
                            .font_weight(FontWeight::BOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(12. * scale))
                            .line_height(px(18. * scale))
                            .text_color(rgb(colors.muted))
                            .child(subtitle),
                    ),
            )
    };

    let prefix_card = option_card(
        "uninstall-opt-prefix",
        eff_prefix,
        busy || remove_only,
        t("remove_prefix"),
        t("deletes_the_wine_proton_folder_and_everything_installed_in_it_saves_included"),
        |modal| modal.remove_prefix = !modal.remove_prefix,
        cx,
    );
    let settings_card = option_card(
        "uninstall-opt-settings",
        eff_settings,
        busy || remove_only,
        t("delete_settings_logs_and_profiles"),
        t(
            "deletes_the_game_record_and_log_folders_when_removing_the_prefix_too_also_deletes_profil",
        ),
        |modal| modal.remove_settings = !modal.remove_settings,
        cx,
    );
    let only_card = option_card(
        "uninstall-opt-only-library",
        remove_only,
        busy,
        t("only_remove_from_library"),
        t("keeps_all_files_and_removes_only_this_peligames_entry"),
        |modal| {
            modal.remove_only = !modal.remove_only;
            modal.remove_prefix = false;
            modal.remove_settings = false;
        },
        cx,
    );

    let viewport = window.viewport_size();
    let side_padding = px(if viewport.width <= px(480.) { 16. } else { 24. });
    let layout_width = (viewport.width - px(32.)).clamp(px(1.), px(600.));
    let layout_height = (viewport.height - px(32.)).max(px(1.));
    let close_button = crate::widgets::dialog::form::close_button(cx, "uninstall-close", busy)
        .absolute()
        .top(px(9.))
        .right(px(10.))
        .border_color(accent.opacity(0.4))
        .when(!busy, |d| {
            d.focusable()
                .tab_index(0)
                .on_click(cx.listener(move |s, _, w, cx| (host.close)(s, w, cx)))
                .on_key_down(cx.listener(move |s, event: &KeyDownEvent, w, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        (host.close)(s, w, cx);
                        cx.stop_propagation();
                    }
                }))
        });

    let panel = div()
        .id("prefix-uninstall-modal")
        .debug_selector(|| "prefix-uninstall-modal".into())
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
        .relative()
        .w(layout_width)
        .max_h(layout_height)
        .rounded(px(22.))
        .clip_corners()
        .overflow_hidden()
        .font_family(crate::widgets::typography::BODY)
        .text_color(rgb(colors.text))
        .flex()
        .flex_col()
        .child(modal.material.layer(colors))
        .child(
            div()
                .relative()
                .flex_shrink_0()
                .min_h(px(56.))
                .pl(side_padding)
                .pr(px(64.))
                .py(px(14.))
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    icons::icon(cx, "library-trash")
                        .size(px(20.))
                        .flex_shrink_0(),
                )
                .child(
                    div()
                        .text_size(px(16. * scale))
                        .line_height(px(22. * scale))
                        .font_weight(FontWeight(650.))
                        .truncate()
                        .child(t(if modal.library_only { "remove_from_library_ask" } else { "uninstall" })),
                )
                .child(close_button),
        )
        .child(
            div()
                .id("prefix-uninstall-body")
                .relative()
                .min_h_0()
                .overflow_y_scroll()
                .px(side_padding)
                .pt(px(4.))
                .pb(px(20.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .text_size(px(13.6 * scale))
                        .line_height(px(20. * scale))
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .child(modal.name.clone()),
                        )
                        .when(!modal.prefix.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(px(12.8 * scale))
                                    .font_family("monospace")
                                    .text_color(rgb(colors.muted))
                                    .child(modal.prefix.clone()),
                            )
                        }),
                )
                .when(!modal.library_only, |d| {
                    d.child(
                        div()
                            .mt(px(14.))
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(prefix_card)
                            .child(settings_card)
                            .child(only_card),
                    )
                })
                .child(
                    div()
                        .mt(px(14.))
                        .text_size(px(12. * scale))
                        .line_height(px(18. * scale))
                        .child(summary),
                )
                .when_some(modal.error.clone(), |d, err| {
                    d.child(
                        div()
                            .mt(px(10.))
                            .text_size(px(13. * scale))
                            .text_color(rgb(0xfca5a5))
                            .child(err),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_shrink_0()
                .flex_wrap()
                .justify_end()
                .gap(px(8.))
                .px(side_padding)
                .py(px(if viewport.width <= px(480.) { 12. } else { 14. }))
                .border_t_1()
                .border_color(rgba(0xa0b1cc1f))
                .bg(rgba(0x00000014))
                .child(
                    stateful_uninstall_button(cx, "uninstall-cancel", t("cancel"), false, !busy)
                        .when(!busy, |d| {
                            d.on_click(cx.listener(move |s, _, w, cx| (host.close)(s, w, cx)))
                                .on_key_down(cx.listener(move |s, event: &KeyDownEvent, w, cx| {
                                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                        (host.close)(s, w, cx);
                                        cx.stop_propagation();
                                    }
                                }))
                        }),
                )
                .child(
                    stateful_uninstall_button(
                        cx,
                        "uninstall-confirm",
                        confirm_label,
                        true,
                        can_confirm,
                    )
                    .when(can_confirm, |d| {
                        d.on_click(cx.listener(move |s, _, w, cx| {
                            if let Some(m) = (host.modal)(s) {
                                w.focus(&m.focus);
                            }
                            (host.confirm)(s, w, cx);
                        }))
                        .on_key_down(cx.listener(move |s, event: &KeyDownEvent, w, cx| {
                                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                    (host.confirm)(s, w, cx);
                                    cx.stop_propagation();
                                }
                            },
                        ))
                    }),
                ),
        );

    div()
        .id("prefix-uninstall-backdrop")
        .track_focus(&modal.focus)
        .tab_group()
        .tab_index(0)
        .tab_stop(false)
        .absolute()
        .inset_0()
        .bg(rgba(0x050810b0))
        .backdrop_blur(crate::widgets::dialog::backdrop_blur(cx))
        .flex()
        .items_center()
        .justify_center()
        .on_key_down(cx.listener(move |s, e: &KeyDownEvent, w, cx| {
            if e.keystroke.key == "escape" {
                (host.close)(s, w, cx);
                cx.stop_propagation();
            }
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |s, _, w, cx| {
                (host.close)(s, w, cx);
                cx.stop_propagation();
            }),
        )
        .child(panel)
        .into_any_element()
}

fn stateful_uninstall_button(
    cx: &App,
    id: &'static str,
    label: String,
    primary: bool,
    enabled: bool,
) -> Stateful<Div> {
    let colors = palette(cx);
    let accent = Hsla::from(rgb(colors.accent));
    crate::widgets::button_frame(cx, id)
        .debug_selector(move || id.into())
        .h(px(36.))
        .px(px(12.))
        .rounded(px(10.))
        .text_size(px(13. * colors.text_scale))
        .font_weight(FontWeight::MEDIUM)
        .bg(if primary {
            accent.opacity(0.18)
        } else {
            rgba(0xa0b1cc12).into()
        })
        .border_color(if primary {
            accent.opacity(0.4)
        } else {
            rgba(0xa0b1cc33).into()
        })
        .when(enabled, |d| {
            d.focusable()
                .tab_index(0)
                .focus(|d| d.border_color(accent))
                .hover(|d| d.border_color(accent.opacity(0.5)))
        })
        .when(!enabled, |d| d.opacity(0.45).cursor_default())
        .child(label)
}
