//! Shared presentation for the game and Add-on Hub report flows.
use crate::{
    state::Shell,
    widgets::{dialog::form::action, icons::icon, input::TextInput, palette},
};
use gpui::{prelude::*, *};
use peligames_desktop::reports::{Report, Submission};

pub(super) struct Form<'a> {
    pub title: &'a Entity<TextInput>,
    pub description: &'a Entity<TextInput>,
    pub discord: &'a Entity<TextInput>,
    pub review: Option<&'a Submission>,
    pub error: Option<&'a str>,
    pub busy: bool,
    pub sent: bool,
}

pub(super) fn trigger(cx: &App, id: &'static str, label: String) -> Stateful<Div> {
    action(cx, id, "bug", label, false, false)
}

fn field(cx: &App, label: String, input: &Entity<TextInput>, reviewed: Option<&str>) -> Div {
    let p = palette(cx);
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(div().font_weight(FontWeight::MEDIUM).child(label))
        .child(
            div()
                .w_full()
                .min_w_0()
                .min_h(px(38.))
                .rounded(px(8.))
                .border_1()
                .border_color(p.line)
                .bg(p.card2)
                .overflow_hidden()
                .child(if let Some(text) = reviewed {
                    div()
                        .px(px(10.))
                        .py(px(8.))
                        .child(text.to_owned())
                        .into_any_element()
                } else {
                    div().w_full().child(input.clone()).into_any_element()
                }),
        )
}

pub(super) fn form(shell: &Shell, state: Form<'_>, cx: &App) -> Div {
    let p = palette(cx);
    let text = |key| shell.i18n.section("reports", key);
    let hint = |copy| {
        div()
            .text_size(px(12. * p.text_scale))
            .text_color(rgb(p.muted))
            .line_height(relative(1.45))
            .child(copy)
    };
    div().flex().flex_col().gap(px(13.))
        .child(hint(text("reportSendHint")))
        .child(hint(shell.i18n.section("ui-report-modal",
            "includes_technical_settings_and_logs_for_this_installation_no_video_audio_screenshots_or")))
        .child(field(cx, text("reportTitleLabel"), state.title, state.review.map(|v| v.title.as_str())))
        .child(field(cx, text("reportDetailsLabel"), state.description, state.review.map(|v| v.description.as_str())))
        .child(field(cx, text("reportDiscordLabel"), state.discord, state.review.map(|v| v.discord.as_str())))
        .child(
            div().flex().items_start().gap(px(9.)).p(px(10.)).rounded(px(9.))
                .bg(Hsla::from(rgb(p.accent)).opacity(0.07))
                .child(icon(cx, "info-title").size(px(15.)).flex_shrink_0().text_color(rgb(p.accent)))
                .child(hint(text("reportPublicNotice"))),
        )
        .when_some(state.error, |d, error| d.child(div().text_color(rgb(0xff6b7a)).child(error.to_owned())))
        .when(state.sent, |d| d.child(div().text_color(rgb(0x49bd84)).child(text("reportSent"))))
        .when(state.busy, |d| d.child(hint(text("loading"))))
}

pub(super) fn preview(
    cx: &App,
    id: &'static str,
    report: &Report,
    text: String,
    tools: Div,
) -> Div {
    let p = palette(cx);
    let summary = format!(
        "{} · {:.1} KB{}",
        report
            .path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy(),
        text.len() as f64 / 1024.,
        if report.truncated { " · (…)" } else { "" }
    );
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(12. * p.text_scale))
                        .text_color(rgb(p.muted))
                        .child(summary),
                )
                .child(tools),
        )
        .child(
            div()
                .id(id)
                .h(px(154.))
                .overflow_y_scroll()
                .p(px(11.))
                .rounded(px(9.))
                .border_1()
                .border_color(p.line)
                .bg(p.card2)
                .font_family("monospace")
                .text_size(px(12. * p.text_scale))
                .line_height(relative(1.5))
                .child(text),
        )
}
