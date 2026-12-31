//! The two ways to play Battle.net games, side by side in the dialog.
use super::{BattleNet, Offer, Work};
use crate::{
    state::Shell,
    widgets::{
        button, button_frame,
        icons::icon,
        palette,
        progress_outline::{Progress, progress_outline},
        transfer,
    },
};
use gpui::{prelude::*, *};

const PROJECT: &str = "https://github.com/GloriousEggroll/openbnet";

impl BattleNet {
    /// The version, whether it is the latest one, or why that is not known.
    pub(super) fn status(&self, text: &dyn Fn(&str) -> String) -> String {
        let latest = self.info.as_ref().and_then(|info| info.latest.as_deref());
        let latest = latest.map(|tag| tag.trim_start_matches('v'));
        if let Some(installed) = &self.installed {
            let mut status = text("installed");
            if let Some(version) = &installed.version {
                status = format!("{status} · {version}");
            }
            return match latest {
                _ if matches!(self.work, Work::Checking) => format!("{status} · {}", text("checking")),
                Some(latest) if self.update().is_some() => {
                    format!("{status} · {} {latest}", text("newVersion"))
                }
                Some(_) if installed.version.is_some() => format!("{status} · {}", text("latest")),
                _ => status,
            };
        }
        match latest {
            _ if matches!(self.work, Work::Checking) => text("checking"),
            Some(_) if self.package().is_none() => text("noPackage"),
            Some(latest) => format!("{} · {} {latest}", text("notInstalled"), text("version")),
            None => text("notInstalled"),
        }
    }
}

impl Shell {
    fn battle_net_text(&self, key: &str) -> String {
        self.i18n.section("battle-net", key)
    }

    pub(in crate::screens) fn battle_net_choice(&self, cx: &mut Context<Self>) -> Div {
        let state = self.battle_net.read(cx);
        let text = |key: &str| self.battle_net_text(key);
        let native = self
            .battle_net_card("native", state.status(&text), cx)
            .child(self.battle_net_note("risk", cx))
            .children(state.error.as_ref().map(|error| {
                let message = match error.strip_prefix("open|") {
                    Some(detail) => format!("{}\n{detail}", text("openFailed")),
                    None => self.update_error_text(error),
                };
                div()
                    .debug_selector(|| "battle-net-error".into())
                    .text_size(px(12. * self.preferences.scale))
                    .text_color(rgb(0xf87171))
                    .child(message)
            }))
            .child(self.battle_net_buttons(cx));
        let windows = self.battle_net_card("windows", text("windowsStatus"), cx).child(
            div().flex().child(
                button(cx, "battle-net-windows", text("installWindows"))
                    .debug_selector(|| "battle-net-windows".into())
                    .on_click(cx.listener(|s, _, window, cx| {
                        s.open_launcher_wizard("battle-net", window, cx)
                    })),
            ),
        );
        div().flex().flex_col().gap(px(12.)).child(native).child(windows)
    }

    fn battle_net_card(&self, kind: &'static str, status: String, cx: &App) -> Div {
        let scale = self.preferences.scale;
        let line = |size: f32| div().text_size(px(size * scale)).line_height(px(size * 1.5 * scale));
        div()
            .debug_selector(move || format!("battle-net-card-{kind}"))
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(16.))
            .rounded(px(14.))
            .border_1()
            .border_color(rgba(0x96a0b42e))
            .bg(rgba(0x96a0b40f))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(icon(cx, "battle-net").flex_shrink_0().size(px(32.)).text_color(rgb(0xcccccc)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(line(15.).font_weight(FontWeight::SEMIBOLD).child(self.battle_net_text(kind)))
                            .child(line(12.).text_color(rgb(palette(cx).muted)).child(status)),
                    ),
            )
            .child(line(12.8).child(self.battle_net_text(&format!("{kind}About"))))
    }

    fn battle_net_note(&self, key: &str, cx: &App) -> Div {
        div()
            .text_size(px(11.5 * self.preferences.scale))
            .line_height(px(17. * self.preferences.scale))
            .text_color(rgb(palette(cx).muted))
            .child(self.battle_net_text(key))
    }

    fn battle_net_buttons(&self, cx: &mut Context<Self>) -> Div {
        let state = self.battle_net.read(cx);
        let row = div().flex().flex_wrap().gap(px(8.));
        let portuguese = self.preferences.language.starts_with("pt");
        let unknown = Progress::Unknown { since: self.animation_epoch };
        match &state.work {
            Work::Checking if state.installed.is_none() => {
                row.child(self.battle_net_progress(self.battle_net_text("checking"), unknown, cx))
            }
            Work::Downloading(transfer) => {
                let label = if state.stopping {
                    self.battle_net_text("cancel")
                } else {
                    transfer.text(portuguese)
                };
                let line = transfer.line().unwrap_or(unknown);
                row.child(
                    self.battle_net_progress(label, line, cx)
                        .cursor_pointer()
                        .on_hover(cx.listener(|s, over: &bool, _, cx| {
                            s.battle_net.update(cx, |state, cx| {
                                state.stopping = *over;
                                cx.notify();
                            })
                        }))
                        .on_click(cx.listener(|s, _, _, cx| s.battle_net.read(cx).cancel_download())),
                )
            }
            Work::Installing(since) => row.child(self.battle_net_progress(
                transfer::phase("installing", portuguese).to_owned(),
                Progress::Unknown { since: *since },
                cx,
            )),
            Work::Idle | Work::Checking => {
                let offer = state.offer();
                let label = match offer {
                    Offer::Install => "install",
                    Offer::Open => "open",
                    Offer::Project => "project",
                    Offer::Retry => "retry",
                };
                let accent = Hsla::from(rgb(palette(cx).accent));
                row.child(
                    button(cx, "battle-net-main", self.battle_net_text(label))
                        .debug_selector(|| "battle-net-main".into())
                        .font_weight(FontWeight::SEMIBOLD)
                        .bg(accent.opacity(0.2))
                        .border_color(accent.opacity(0.4))
                        .on_click(cx.listener(move |s, _, _, cx| s.battle_net_action(offer, cx))),
                )
                .when(state.update().is_some(), |row| {
                    row.child(
                        button(cx, "battle-net-update", self.battle_net_text("update"))
                            .debug_selector(|| "battle-net-update".into())
                            .on_click(cx.listener(|s, _, _, cx| s.battle_net_action(Offer::Install, cx))),
                    )
                })
            }
        }
    }

    fn battle_net_action(&mut self, offer: Offer, cx: &mut Context<Self>) {
        match offer {
            Offer::Install => self.battle_net.update(cx, |state, cx| state.install(cx)),
            Offer::Retry => self.battle_net.update(cx, |state, cx| state.check(cx)),
            Offer::Project => {
                if let Err(error) = self.services.open_project_url(PROJECT) {
                    self.push_notice("error", None, error, None, cx);
                }
            }
            Offer::Open => {
                if self.battle_net.update(cx, |state, cx| state.open(cx)) {
                    self.close_battle_net_choice(cx);
                    let message = self.battle_net_text("opening");
                    self.push_notice("info", None, message, None, cx);
                }
            }
        }
    }

    /// The button of what is going on, with its progress around it.
    fn battle_net_progress(&self, label: String, progress: Progress, cx: &App) -> Stateful<Div> {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let still = self.preferences.reduce_motion || p.performance;
        // Has no height and keeps the width while the text changes.
        let widest = div().h(px(0.)).overflow_hidden().whitespace_nowrap().child(transfer::WIDEST);
        button_frame(cx, "battle-net-progress")
            .debug_selector(|| "battle-net-progress".into())
            .relative()
            .bg(accent.opacity(0.1))
            .border_color(accent.opacity(0.22))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_default()
            .child(div().flex().flex_col().items_center().child(widest).child(label))
            .child(progress_outline(progress, rems(0.5), accent, still))
    }
}
