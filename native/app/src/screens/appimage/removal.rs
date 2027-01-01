//! MaintenancePreferences.tsx (uninstall): what is removed is shown before it can be accepted.
use super::{Event, Integration, Operation};
use crate::{
    i18n::Translations,
    screens::titlebar,
    widgets::{dialog::form, icons::icon, palette, toggle, typography},
};
use gpui::{prelude::*, *};
use std::path::PathBuf;

pub(super) fn text(i18n: &Translations, key: &str) -> String {
    i18n.section("ui-maintenance-preferences", key)
}

pub(super) struct Removal {
    pub(super) paths: Vec<PathBuf>,
    pub(super) accepted: bool,
    expanded: bool,
    error: Option<String>,
}

impl Integration {
    /// Finds what the removal deletes and shows it for confirmation.
    pub(crate) fn review_removal(&mut self, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.run(Operation::Reviewing, cx, |backend| backend.removal(), |this, result, cx| {
            match result {
                Ok(paths) => {
                    this.removal = Some(Removal {
                        paths,
                        accepted: false,
                        expanded: false,
                        error: None,
                    });
                }
                Err(error) => cx.emit(Event::Failed(Operation::Reviewing, error)),
            }
        });
    }

    fn close_removal(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if !self.busy() {
            self.removal = None;
            cx.notify();
        }
    }

    fn confirm_removal(&mut self, cx: &mut Context<Self>) {
        if !self.busy() && self.removal.as_ref().is_some_and(|removal| removal.accepted) {
            cx.emit(Event::Removing);
        }
    }

    pub(super) fn refuse_removal(&mut self, error: String, cx: &mut Context<Self>) {
        if let Some(removal) = &mut self.removal {
            removal.error = Some(error.clone());
        }
        cx.emit(Event::Failed(Operation::Removing, error));
        cx.notify();
    }

    pub(super) fn remove(&mut self, cx: &mut Context<Self>) {
        let Some(removal) = &mut self.removal else {
            return;
        };
        removal.error = None;
        let paths = removal.paths.clone();
        self.run(
            Operation::Removing,
            cx,
            move |backend| backend.remove(&paths),
            |this, result, cx| match result {
                Ok(()) => this.finish(cx),
                Err(error) => this.refuse_removal(error, cx),
            },
        );
    }

    pub(super) fn removal_dialog(
        &self,
        i18n: &Translations,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(removal) = &self.removal else {
            return Empty.into_any_element();
        };
        if !self.focus.contains_focused(window, cx) {
            self.focus.focus(window);
        }
        let colors = palette(cx);
        let text = |key| text(i18n, key);
        let busy = self.busy();
        let note = |key| {
            div()
                .line_height(relative(1.55))
                .text_color(rgb(colors.muted))
                .child(text(key))
        };
        let folders = div()
            .id("appimage-removal-folders")
            .debug_selector(|| "appimage-removal-folders".into())
            .flex()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .child(
                icon(cx, "chevronDown")
                    .size(px(14.))
                    .text_color(rgb(colors.muted))
                    .when(!removal.expanded, |arrow| {
                        arrow.with_transformation(Transformation::rotate(percentage(0.75)))
                    }),
            )
            .child(
                text("affected_folders").replace("{{count}}", &removal.paths.len().to_string()),
            )
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(removal) = &mut this.removal {
                    removal.expanded = !removal.expanded;
                    cx.notify();
                }
            }));
        let body = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(note(
                "peligames_will_close_to_remove_this_installation_your_games_accounts_and_settings_remain",
            ))
            .child(folders)
            .when(removal.expanded, |body| {
                body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .p(px(12.))
                        .rounded(px(12.))
                        .bg(colors.card)
                        .font_family(typography::CODE)
                        .text_size(px(12. * colors.text_scale))
                        .children(
                            removal
                                .paths
                                .iter()
                                .map(|path| div().child(path.to_string_lossy().into_owned())),
                        ),
                )
            })
            .child(note(
                "the_operation_finishes_with_peligames_closed_it_only_opens_again_if_you_start_it_manuall",
            ))
            .children(removal.error.as_ref().map(|error| {
                div()
                    .text_color(rgb(0xf87171))
                    .child(error.clone())
            }));
        let ready = removal.accepted && !busy;
        let actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .id("appimage-removal-accept")
                    .debug_selector(|| "appimage-removal-accept".into())
                    .flex_1()
                    .min_w(px(260.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(toggle::checkbox(cx, removal.accepted))
                    .child(text("i_understand_the_application_and_shortcuts_will_be_removed"))
                    .when(!busy, |d| {
                        d.focusable().cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                            if let Some(removal) = &mut this.removal {
                                removal.accepted = !removal.accepted;
                                cx.notify();
                            }
                        }))
                    }),
            )
            .child(
                form::action(cx, "appimage-removal-cancel", "", text("cancel"), false, busy)
                    .on_click(cx.listener(|this, _, window, cx| this.close_removal(window, cx))),
            )
            .child(
                form::action(
                    cx,
                    "appimage-removal-confirm",
                    "",
                    String::new(),
                    false,
                    !ready,
                )
                .border_color(rgba(0xf8717166))
                .bg(rgba(0xf8717126))
                .child(icon(cx, "library-trash").size(px(15.)))
                .child(text(if busy { "please_wait" } else { "uninstall_and_close" }))
                .on_click(cx.listener(|this, _, _, cx| this.confirm_removal(cx))),
            );
        let top = px(titlebar::height(cx));
        form::modal_with_width(
            cx,
            form::Frame {
                id: "appimage-removal",
                close_id: "appimage-removal-close",
                icon: "library-trash",
                top,
                title: text("uninstall_appimage"),
                focus: &self.focus,
                material: &self.material,
                busy,
                scroll_body: true,
            },
            body,
            actions,
            Self::close_removal,
            px(820.),
        )
    }
}
