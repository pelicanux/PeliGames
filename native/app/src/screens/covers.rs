//! CoverPreferences: SteamGridDB API key settings panel (`SettingsPage::Covers`).
use crate::{
    state::Shell,
    widgets::{input::TextInput, *},
};
use gpui::{prelude::*, *};
use peligames_desktop::DesktopServices;

pub struct State {
    pub key_input: Entity<TextInput>,
    pub show: bool,
    pub configured: bool,
    pub last_draft: String,
    pub suppressing_sync: bool,
}

impl State {
    pub fn new(services: &DesktopServices, cx: &mut App) -> Self {
        let saved = services
            .steamgriddb_api_key()
            .ok()
            .flatten()
            .unwrap_or_default();
        let configured = !saved.is_empty();
        let initial = saved.clone();
        let key_input = cx.new(move |cx| {
            let mut input = TextInput::new("", cx);
            input.set_masked(true, cx);
            input.set_max_len(Some(128));
            if !initial.is_empty() {
                input.set_content(initial, cx);
            }
            input
        });
        Self {
            key_input,
            show: false,
            configured,
            last_draft: saved,
            suppressing_sync: false,
        }
    }
}

fn cover_button(
    cx: &App,
    id: &'static str,
    label: String,
    enabled: bool,
) -> Stateful<Div> {
    let colors = palette(cx);
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .focusable()
        .min_h(px(34.))
        .px(px(12.))
        .py(px(7.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(11.))
        .border_1()
        .border_color(colors.line)
        .bg(colors.card2)
        .text_color(rgb(colors.text))
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .when(!enabled, |s| s.opacity(0.4))
        .when(enabled, |s| {
            s.cursor_pointer().hover(|s| {
                s.border_color(Hsla::from(rgb(colors.accent)).opacity(0.6))
                    .bg(Hsla::from(rgb(colors.accent)).opacity(0.12))
            })
        })
        .child(label)
}

impl Shell {
    pub(crate) fn sync_cover_api_key(&mut self, cx: &mut Context<Self>) {
        if self.covers.suppressing_sync {
            return;
        }
        let raw = self.covers.key_input.read(cx).content.to_string();
        if raw == self.covers.last_draft {
            return;
        }
        self.covers.last_draft = raw.clone();
        match self.services.set_steamgriddb_api_key(&raw) {
            Ok(saved) => {
                self.covers.configured = saved.is_some();
            }
            Err(error) => {
                self.message = Some(error);
            }
        }
        cx.notify();
    }

    pub(crate) fn clear_cover_api_key(&mut self, cx: &mut Context<Self>) {
        self.covers.suppressing_sync = true;
        self.covers
            .key_input
            .update(cx, |input, cx| input.clear(cx));
        self.covers.suppressing_sync = false;
        self.covers.last_draft.clear();
        match self.services.set_steamgriddb_api_key("") {
            Ok(_) => {
                self.covers.configured = false;
            }
            Err(error) => {
                self.message = Some(error);
            }
        }
        cx.notify();
    }

    pub(crate) fn toggle_cover_api_key_visibility(&mut self, cx: &mut Context<Self>) {
        self.covers.show = !self.covers.show;
        let show = self.covers.show;
        self.covers
            .key_input
            .update(cx, |input, cx| input.set_masked(!show, cx));
        cx.notify();
    }

    pub fn covers_screen(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let scale = self.preferences.scale;
        let width =
            (f32::from(window.bounds().size.width) - self.sidebar_frame.slot - 66.).min(1424.);
        let colors = palette(cx);
        let placeholder = self.i18n.section("steamgrid", "placeholder");
        self.covers
            .key_input
            .update(cx, |input, cx| input.set_placeholder(placeholder, cx));
        let has_draft = !self.covers.key_input.read(cx).content.is_empty();
        let show = self.covers.show;

        let header = div()
            .mb(px(20.))
            .child(
                div()
                    .text_size(px(28. * scale))
                    .font_weight(FontWeight::BOLD)
                    .child(self.i18n.section("preferences", "covers")),
            )
            .child(
                div()
                    .mt(px(6.))
                    .text_size(px(15. * scale))
                    .line_height(px(22. * scale))
                    .text_color(rgb(colors.muted))
                    .child(self.i18n.section("preferences", "coversHint")),
            );

        let card = div()
            .id("cover-api-section")
            .debug_selector(|| "cover-api-section".into())
            .min_w_0()
            .p(px(20.))
            .rounded(px(16.))
            .border_1()
            .border_color(colors.line)
            .bg(if colors.opaque {
                rgb(colors.surface)
            } else {
                colors.card
            })
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .text_size(px(17. * scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(colors.text))
                    .child(self.i18n.section("steamgrid", "title")),
            )
            .child(
                div()
                    .text_size(px(13. * scale))
                    .line_height(px(19.5 * scale))
                    .text_color(rgb(colors.muted))
                    .child(self.i18n.section("steamgrid", "description")),
            )
            .child(
                div()
                    .mt(px(4.))
                    .text_size(px(13.5 * scale))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(colors.text))
                    .child(self.i18n.section("steamgrid", "keyLabel")),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("steamgrid-api-key")
                            .debug_selector(|| "steamgrid-api-key".into())
                            .flex_1()
                            .min_w(px(240.))
                            .px(px(8.))
                            .rounded(px(11.))
                            .border_1()
                            .border_color(colors.line)
                            .bg(rgb(colors.surface))
                            .child(self.covers.key_input.clone()),
                    )
                    .child(
                        cover_button(
                            cx,
                            "covers-toggle-key",
                            self.i18n
                                .section("steamgrid", if show { "hide" } else { "show" }),
                            true,
                        )
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.toggle_cover_api_key_visibility(cx);
                        })),
                    )
                    .child(
                        cover_button(
                            cx,
                            "covers-remove-key",
                            self.i18n.section("steamgrid", "remove"),
                            has_draft,
                        )
                        .when(has_draft, |b| {
                            b.on_click(cx.listener(|s, _, _, cx| {
                                s.clear_cover_api_key(cx);
                            }))
                        }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12. * scale))
                            .line_height(px(18. * scale))
                            .text_color(rgb(colors.muted))
                            .child(self.i18n.section("steamgrid", "localOnly")),
                    )
                    .child(
                        cover_button(
                            cx,
                            "covers-get-key",
                            format!("{} ↗", self.i18n.section("steamgrid", "getKey")),
                            true,
                        )
                        .on_click(|_, _, cx| {
                            cx.open_url("https://www.steamgriddb.com/profile/preferences/api");
                        }),
                    ),
            )
            .child(
                div()
                    .text_size(px(13. * scale))
                    .line_height(px(19.5 * scale))
                    .text_color(rgb(colors.muted))
                    .child(self.i18n.section("steamgrid", "rescanHint")),
            );

        div()
            .id("covers-settings-scroll")
            .size_full()
            .overflow_y_scroll()
            .p(px(22.))
            .child(div().w(px(width)).mx_auto().child(header).child(card))
            .into_any_element()
    }
}
