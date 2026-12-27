//! AppImageInstallPreferences: installs the AppImage in use and removes the installed one.
use super::{outline, section};
use crate::{state::Shell, widgets::*};
use gpui::{prelude::*, *};

impl Shell {
    pub(super) fn appimage_section(&self, cx: &mut Context<Self>) -> Option<Div> {
        let appimage = self.appimage.read(cx);
        if !appimage.from_appimage() {
            return None;
        }
        let target = appimage.offer().map(str::to_owned);
        let (busy, installing) = (appimage.busy(), appimage.installing());
        let error = appimage.error().map(str::to_owned);
        let welcome = |key| self.i18n.section("welcome", key);
        let maintenance = |key| self.i18n.section("ui-maintenance-preferences", key);
        let muted = rgb(palette(cx).muted);
        let remove = section(
            cx,
            maintenance("uninstall_appimage"),
            maintenance(
                "peligames_will_close_to_remove_this_installation_your_games_accounts_and_settings_remain",
            ),
        )
        .child(
            div().flex().child(
                outline(
                    cx,
                    "maintenance-appimage-remove",
                    maintenance("uninstall_appimage"),
                    "library-trash",
                )
                .border_color(rgba(0xf8717133))
                .bg(rgba(0xf871710d))
                .when(busy, |button| button.opacity(0.5))
                .on_click(cx.listener(|s, _, _, cx| {
                    s.appimage.update(cx, |appimage, cx| appimage.review_removal(cx));
                })),
            ),
        );
        let install = target.map(|target| {
            section(cx, welcome("installTitle"), welcome("installHint"))
                .child(
                    div()
                        .mb(px(10.))
                        .font_family(typography::CODE)
                        .text_size(px(12.))
                        .text_color(muted)
                        .child(target),
                )
                .child(
                    div().flex().child(
                        outline(
                            cx,
                            "maintenance-appimage-install",
                            welcome(if installing { "installing" } else { "installButton" }),
                            "download",
                        )
                        .when(busy, |button| button.opacity(0.5))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.appimage.update(cx, |appimage, cx| appimage.install(cx));
                        })),
                    ),
                )
                .children(error.map(|error| {
                    div()
                        .mt(px(10.))
                        .text_size(px(12.))
                        .text_color(rgb(0xf87171))
                        .child(error)
                }))
        });
        Some(div().children(install).child(remove))
    }
}
