//! AppImageInstallPreferences: installs the AppImage in use and removes the installed one.
use super::{outline, page::row};
use crate::{state::Shell, widgets::*};
use gpui::{prelude::*, *};

impl Shell {
    pub(super) fn appimage_removal_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let appimage = self.appimage.read(cx);
        if !appimage.from_appimage() {
            return None;
        }
        let busy = appimage.busy();
        let button = outline(cx, "maintenance-appimage-remove", self.mt("remove_open"), "")
            .border_color(rgba(0xf8717155))
            .bg(rgba(0xf871711a))
            .text_color(rgb(if palette(cx).light { 0xb42318 } else { 0xffa3a3 }))
            .when(busy, |button| button.opacity(0.5))
            .on_click(cx.listener(|s, _, _, cx| {
                s.appimage.update(cx, |appimage, cx| appimage.review_removal(cx));
            }));
        let (title, hint) = (self.mt("remove"), self.mt("remove_hint"));
        Some(row(cx, "library-trash", title, hint, button).into_any_element())
    }

    /// Only while the AppImage in use is not installed.
    pub(super) fn appimage_install_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let appimage = self.appimage.read(cx);
        let target = appimage.offer().filter(|_| appimage.from_appimage())?.to_owned();
        let (busy, installing) = (appimage.busy(), appimage.installing());
        let error = appimage.error().map(str::to_owned);
        let welcome = |key| self.i18n.section("welcome", key);
        let label = welcome(if installing { "installing" } else { "installButton" });
        let button = outline(cx, "maintenance-appimage-install", label, "")
            .when(busy, |button| button.opacity(0.5))
            .on_click(cx.listener(|s, _, _, cx| {
                s.appimage.update(cx, |appimage, cx| appimage.install(cx));
            }));
        let hint = format!("{}\n{target}", self.mt("install_hint"));
        let error = error.map(|error| {
            div()
                .pb(px(12.))
                .text_size(px(12.))
                .text_color(rgb(if palette(cx).light { 0xb42318 } else { 0xf87171 }))
                .child(error)
        });
        let line = row(cx, "download", welcome("installTitle"), hint, button);
        Some(div().child(line).children(error).into_any_element())
    }
}
