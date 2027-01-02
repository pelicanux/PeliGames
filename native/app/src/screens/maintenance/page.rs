//! The page of the launcher itself: its version, then one line for each option with its control at
//! the end. What takes something away is the last.
use super::{outline, preference_section};
use crate::{state::Shell, widgets::*};
use gpui::{prelude::*, *};

const WIDTH: f32 = 860.;

/// A title over the lines of a card, with a divider between them.
fn group(cx: &App, title: Option<String>, rows: Vec<AnyElement>) -> Div {
    let p = palette(cx);
    let lines = rows.into_iter().enumerate().map(|(index, row)| {
        div().when(index > 0, |line| line.border_t_1().border_color(p.line)).child(row)
    });
    div()
        .mt(px(18.))
        .children(title.map(|title| {
            div()
                .mb(px(8.))
                .pl(px(4.))
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.muted))
                .child(title)
        }))
        .child(preference_section(cx).px(px(18.)).py(px(4.)).children(lines))
}

pub(super) fn row(cx: &App, drawing: &str, title: String, hint: String, control: impl IntoElement) -> Div {
    let p = palette(cx);
    div()
        .min_h(px(62.))
        .py(px(10.))
        .flex()
        .items_center()
        .gap(px(14.))
        .child(
            icons::icon(cx, drawing).size(px(18.)).flex_shrink_0().text_color(rgb(p.muted)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).child(title))
                .when(!hint.is_empty(), |text| {
                    text.child(
                        div()
                            .mt(px(2.))
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .text_color(rgb(p.muted))
                            .child(hint),
                    )
                }),
        )
        .child(div().flex_shrink_0().child(control))
}

/// The whole line turns the option on and off.
fn switch(
    cx: &App,
    id: &'static str,
    drawing: &str,
    title: String,
    hint: String,
    on: bool,
) -> Stateful<Div> {
    let rail = toggle::option(cx, SharedString::from(format!("{id}-rail")), on, false);
    row(cx, drawing, title, hint, rail)
        .id(id)
        .debug_selector(move || id.into())
        .focusable()
        .cursor_pointer()
}

impl Shell {
    pub fn maintenance_screen(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = |key: &str| self.i18n.section("preferences", key);
        let launcher = vec![
            switch(
                cx,
                "maintenance-window-size",
                "maximize",
                self.mt("window_size"),
                self.mt("window_size_hint"),
                self.preferences.window_size.remember,
            )
            .on_click(cx.listener(|s, _, window, cx| s.switch_window_size(window, cx)))
            .into_any_element(),
            switch(
                cx,
                "maintenance-channel",
                "hub-bolt",
                p("experimentalUpdates"),
                self.mt("channel_hint"),
                self.maintenance.channel.unwrap_or(false),
            )
            .on_click(cx.listener(|s, _, _, cx| s.switch_update_channel(cx)))
            .into_any_element(),
            row(
                cx,
                "installation-info",
                self.mt("tour"),
                self.mt("tour_hint"),
                outline(cx, "maintenance-tour", self.mt("tour_open"), "")
                    .on_click(cx.listener(|s, _, _, cx| s.open_welcome(cx))),
            )
            .into_any_element(),
        ];
        let developer = self.maintenance.developer;
        let mut diagnostics = vec![
            row(
                cx,
                "logs",
                self.mt("logs"),
                self.mt("logs_hint"),
                outline(cx, "maintenance-logs", self.mt("logs_open"), "")
                    .on_click(cx.listener(|s, _, _, cx| s.open_launcher_log(cx))),
            )
            .into_any_element(),
            row(
                cx,
                "bug",
                p("developerMode"),
                String::new(),
                icons::icon(cx, if developer { "chevronDown" } else { "hub-right" })
                    .size(px(16.))
                    .text_color(rgb(palette(cx).muted)),
            )
            .id("maintenance-developer")
            .debug_selector(|| "maintenance-developer".into())
            .focusable()
            .cursor_pointer()
            .on_click(cx.listener(|s, _, _, cx| {
                s.maintenance.developer = !s.maintenance.developer;
                cx.notify();
            }))
            .into_any_element(),
        ];
        if developer {
            let meter = switch(
                cx,
                "maintenance-meter",
                "monitoring",
                p("frameRateMeter"),
                p("frameRateMeterHint"),
                self.preferences.frame_rate_meter,
            )
            .on_click(cx.listener(|s, _, _, cx| {
                s.preferences.frame_rate_meter = !s.preferences.frame_rate_meter;
                s.maintenance.frames.clear();
                s.save_preferences(cx);
            }));
            diagnostics.push(meter.into_any_element());
        }
        let reset = row(
            cx,
            "repair",
            self.mt("restore"),
            self.mt("restore_hint"),
            outline(cx, "maintenance-reset", self.mt("restore_open"), "").on_click(cx.listener(
                |s, _, _, cx| {
                    s.maintenance.reset_open = true;
                    cx.notify();
                },
            )),
        );
        let mut careful = vec![reset.into_any_element()];
        careful.extend(self.appimage_removal_row(cx));
        let install = self.appimage_install_row(cx).map(|row| group(cx, None, vec![row]));
        div()
            .id("maintenance-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.maintenance.scroll)
            .px(px(32.))
            .pt(px(28.))
            .pb(px(40.))
            .font_family(typography::BODY)
            .child(
                div()
                    .w_full()
                    .max_w(px(WIDTH))
                    .mx_auto()
                    .child(
                        div()
                            .mb(px(18.))
                            .text_size(px(28.))
                            .font_weight(FontWeight::BOLD)
                            .child(self.i18n.modern("settings")),
                    )
                    .child(self.maintenance_version(cx))
                    .child(group(cx, None, launcher))
                    .child(group(cx, Some(self.mt("trouble")), diagnostics))
                    .children(install)
                    .child(group(cx, Some(self.mt("careful")), careful)),
            )
            .into_any_element()
    }

    /// The version in use and the same step that the title bar offers for it.
    fn maintenance_version(&self, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let updater = self.launcher_updates.read(cx);
        let (checking, busy) = (updater.checking(), updater.busy());
        let urgent = updater.available() || busy && !checking;
        let standing = self.update_standing(updater);
        let label = self.mt(match (checking, urgent) {
            (true, _) => "checking",
            (_, true) => "update_open",
            _ => "update_check",
        });
        let button = outline(cx, "maintenance-update", label, "")
            .when(urgent, |button| {
                button
                    .bg(rgb(p.tones.button))
                    .border_color(rgb(p.tones.button))
                    .text_color(rgb(p.tones.foreground))
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .when(checking, |button| button.opacity(0.6))
            .on_click(cx.listener(|s, _, window, cx| s.activate_chrome("update", window, cx)));
        div()
            .p(px(18.))
            .rounded(px(18.))
            .border_1()
            .border_color(accent.opacity(0.28))
            .bg(linear_gradient(
                100.,
                linear_color_stop(accent.opacity(0.2), 0.),
                linear_color_stop(accent.opacity(0.04), 0.75),
            ))
            .backdrop_blur(px(p.page_blur))
            .flex()
            .items_center()
            .gap(px(16.))
            .child(brand::logo(52.).flex_shrink_0())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::BOLD)
                            .child(format!("PeliGames v{}", peligames_desktop::launcher_updates::version())),
                    )
                    .child(
                        div()
                            .mt(px(2.))
                            .text_size(px(13.))
                            .text_color(rgb(p.muted))
                            .child(standing),
                    ),
            )
            .child(button.flex_shrink_0())
    }

    fn switch_update_channel(&mut self, cx: &mut Context<Self>) {
        let next = !self.maintenance.channel.unwrap_or(false);
        match self.services.set_experimental_updates(next) {
            Ok(()) => {
                self.maintenance.channel = Some(next);
                self.launcher_updates.update(cx, |updater, cx| updater.check(true, cx));
            }
            Err(error) => self.message = Some(error),
        }
        cx.notify();
    }
}
