//! What a console or a computer on the TV needs: opening in full screen and from Steam.
use super::{
    steam::{Change, SteamLibrary},
    *,
};
use peligames_desktop::steam_shortcut::{COVER, Presence};
use std::sync::{Arc, LazyLock};

static PICTURE: LazyLock<Arc<Image>> =
    LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Jpeg, COVER.to_vec())));

impl Shell {
    pub(super) fn interface_console(&self, scale: f32, cx: &mut Context<Self>) -> Div {
        let text = |key| self.i18n.section("console", key);
        let start = card(cx)
            .child(self.section_heading(
                cx,
                "fullscreen",
                text("full_screen"),
                text("full_screen_hint"),
                scale,
            ))
            .child(
                toggle::row(
                    cx,
                    "console-at-start",
                    text("at_start"),
                    text("at_start_hint"),
                    self.preferences.full_screen.at_start,
                )
                .on_click(cx.listener(|s, _, _, cx| s.toggle_full_screen_at_start(cx))),
            );
        div()
            .debug_selector(|| "interface-console".into())
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(start)
            .child(self.steam_card(scale, cx))
    }

    pub(crate) fn toggle_full_screen_at_start(&mut self, cx: &mut Context<Self>) {
        let chosen = &mut self.preferences.full_screen;
        chosen.at_start = !chosen.at_start;
        self.save_preferences(cx);
    }

    fn steam_card(&self, scale: f32, cx: &mut Context<Self>) -> Div {
        let text = |key| self.i18n.section("console", key);
        let steam = self.steam_library.read(cx);
        let status = steam.status;
        let presence = status.map(|status| status.presence);
        let changing = steam.changing;
        let state = match (presence, steam.error.is_some()) {
            (Some(Presence::NoSteam), _) => Some("no_steam"),
            (Some(Presence::OnlyFlatpak), _) => Some("only_flatpak"),
            (Some(Presence::Absent), _) => Some("absent"),
            (Some(Presence::Added), _) => Some("added"),
            (Some(Presence::Outdated), _) => Some("outdated"),
            (None, true) => None,
            (None, false) => Some("checking"),
        };
        let add = match presence {
            Some(Presence::Absent) => Some("add"),
            Some(Presence::Outdated) => Some("update"),
            _ => None,
        };
        let can_remove = matches!(presence, Some(Presence::Added | Presence::Outdated));
        let restarts =
            status.is_some_and(|status| status.steam_open) && (add.is_some() || can_remove);
        let error = steam.error.clone();
        let button = |change: Change, label: String, cx: &mut Context<Self>| {
            let (id, drawing) = match change {
                Change::Add => ("console-steam-add", "library-steam"),
                Change::Remove => ("console-steam-remove", "library-trash"),
            };
            let working = changing == Some(change);
            let accent = rgb(palette(cx).accent);
            let picture = if working {
                icons::loading_ring(cx, px(16.), self.preferences.reduce_motion)
            } else {
                icon(cx, drawing).size(px(16.)).into_any_element()
            };
            div()
                .id(id)
                .debug_selector(move || id.into())
                .focusable()
                .tab_index(0)
                .px(px(15.))
                .py(px(10.))
                .flex()
                .items_center()
                .gap(px(9.))
                .rounded(px(12.))
                .border_1()
                .border_color(palette(cx).line)
                .bg(palette(cx).card2)
                .text_size(px(13. * scale))
                .font_weight(FontWeight::SEMIBOLD)
                .when(change == Change::Add, |d| {
                    d.bg(Hsla::from(accent).opacity(0.2))
                        .border_color(Hsla::from(accent).opacity(0.55))
                })
                .when(changing.is_some() && !working, |d| d.opacity(0.5))
                .when(changing.is_none(), |d| {
                    d.cursor_pointer().hover(move |d| d.bg(Hsla::from(accent).opacity(0.3)))
                })
                .child(picture)
                .child(if working { text("working") } else { label })
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.steam_library.update(cx, |steam, cx| steam.change(change, cx));
                }))
        };
        let buttons = div()
            .flex()
            .flex_wrap()
            .gap(px(10.))
            .children(add.map(|label| button(Change::Add, text(label), cx)))
            .children(can_remove.then(|| button(Change::Remove, text("remove"), cx)));
        card(cx)
            .flex()
            .gap(px(22.))
            .items_center()
            .child(
                img(PICTURE.clone())
                    .w(px(120.))
                    .h(px(180.))
                    .flex_shrink_0()
                    .rounded(px(10.))
                    .object_fit(ObjectFit::Cover),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.section_heading(
                        cx,
                        "library-steam",
                        text("steam"),
                        text("steam_hint"),
                        scale,
                    ))
                    .children(state.map(|state| {
                        let good = presence == Some(Presence::Added);
                        div()
                            .debug_selector(move || format!("console-steam-{state}-state"))
                            .mb(px(12.))
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .text_size(px(13. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if good { rgb(0x6ee7a8) } else { rgb(palette(cx).text) })
                            .when(good, |d| {
                                d.child(
                                    icon_colored("interface-check", rgb(0x6ee7a8)).size(px(15.)),
                                )
                            })
                            .child(text(state))
                    }))
                    .child(buttons)
                    .when(restarts, |d| {
                        d.child(div().mt(px(9.)).child(copy(cx, text("restarts"), 12. * scale)))
                    })
                    .children(error.map(|error| {
                        div()
                            .debug_selector(|| "console-steam-error".into())
                            .mt(px(10.))
                            .text_size(px(12. * scale))
                            .text_color(rgb(0xf87171))
                            .child(error)
                    })),
            )
    }

    /// Opens a tab of the page; the one of consoles asks Steam again.
    pub(super) fn show_interface_tab(&mut self, tab: InterfaceTab, cx: &mut Context<Self>) {
        self.interface_tab = tab;
        if tab == InterfaceTab::Console {
            self.steam_library.update(cx, SteamLibrary::refresh);
        }
        cx.notify();
    }
}
