//! The updates of the installed add-ons: what each one brings, one button for all of them and the
//! queue while it goes on.
use super::*;
use crate::widgets::{icons::loading_ring, pelican_loading::pelican_loading, transfer, typography};
use peligames_addon_kit::{catalog::Entry, storefront::localized};

const ICON: f32 = 48.;
const NOTES: f32 = 12.5;

impl Shell {
    /// How many installed add-ons have a newer version.
    pub(super) fn hub_update_count(&self) -> usize {
        let entries = self.hub_catalog();
        entries.iter().filter(|entry| self.hub_outdated(entry)).count()
    }

    fn hub_outdated(&self, entry: &Entry) -> bool {
        let overview = self.hub.overview.as_ref();
        overview.is_some_and(|overview| overview.status(entry).update.is_some())
    }

    /// What is out of date and what this visit already updated, in the order of the store.
    fn hub_update_rows(&self, cx: &App) -> Vec<Entry> {
        let mut entries = self.hub_entries(cx);
        entries.retain(|entry| {
            self.hub_outdated(entry) || self.hub.queue.updated(&entry.manifest.id)
        });
        entries
    }

    pub(super) fn hub_updates(&mut self, width: f32, cx: &mut Context<Self>) -> Div {
        let rows = self.hub_update_rows(cx);
        let head = self.hub_updates_head(&rows, cx);
        let empty = rows.is_empty();
        let rows: Vec<_> = rows.iter().map(|entry| self.hub_update_row(entry, width, cx)).collect();
        div()
            .debug_selector(|| "hub-updates".into())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(head)
            .children(rows)
            .children(empty.then(|| self.hub_up_to_date(cx)))
    }

    /// What there is to do, with the button that looks for updates and the one that does it all.
    fn hub_updates_head(&mut self, rows: &[Entry], cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let pending: Vec<_> = rows
            .iter()
            .filter(|entry| self.hub_outdated(entry))
            .filter(|entry| self.hub.queue.job(&entry.manifest.id).is_none())
            .collect();
        let ids: Vec<_> = pending.iter().map(|entry| entry.manifest.id.clone()).collect();
        let bytes = pending
            .iter()
            .filter_map(|entry| entry.artifacts.get(&self.hub.overview.as_ref()?.platform))
            .map(|artifact| artifact.bytes)
            .sum();
        let running = self.hub.queue.running();
        let (title, detail) = if running {
            let waiting = match self.hub.queue.waiting() {
                0 => self.ht("queue_stay"),
                count => {
                    let waiting = self.ht("queue_waiting").replace("{{count}}", &count.to_string());
                    format!("{waiting} · {}", self.ht("queue_stay"))
                }
            };
            (self.ht("queue_running"), waiting)
        } else if ids.is_empty() {
            (self.ht("updates"), String::new())
        } else {
            let key = if ids.len() == 1 { "updates_one" } else { "updates_many" };
            let size = transfer::size(bytes, self.preferences.language.starts_with("pt"));
            (self.ht(key).replace("{{count}}", &ids.len().to_string()), size)
        };
        let checking = self.hub.catalog_refreshing;
        let label = self.ht(if checking { "checking_updates" } else { "check_updates" });
        let check = self
            .hub_control("hub-check-updates".into(), String::new(), Action::Refresh, cx)
            .rounded_full()
            .px(px(14.))
            .child(if checking {
                loading_ring(cx, px(14.), self.preferences.reduce_motion).into_any_element()
            } else {
                icon(cx, "hub-repair").size(px(14.)).into_any_element()
            })
            .child(label);
        let all = if running {
            let label = self.ht("cancel_all");
            Some(
                self.hub_control("hub-cancel-all".into(), label, Action::GiveUp(None), cx)
                    .rounded_full()
                    .px(px(16.)),
            )
        } else if ids.len() > 1 {
            let solid = Hsla::from(rgb(p.tones.button));
            Some(
                self.hub_raw_control(
                    "hub-update-all".into(),
                    self.ht("update_all"),
                    Action::Install(ids),
                    cx,
                )
                .rounded_full()
                .px(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .bg(solid)
                .border_color(solid)
                .text_color(rgb(p.tones.foreground))
                .hover(move |d| d.bg(solid.opacity(0.86))),
            )
        } else {
            None
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .mb(px(4.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.))
                    .child(div().text_size(px(17.)).font_weight(FontWeight::BOLD).child(title))
                    .children((!detail.is_empty()).then(|| {
                        div().text_size(px(12.)).text_color(rgb(p.muted)).child(detail)
                    })),
            )
            .child(check)
            .children(all)
    }

    fn hub_update_row(&mut self, entry: &Entry, width: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        let id = entry.manifest.id.clone();
        let status = self
            .hub
            .overview
            .as_ref()
            .map(|overview| overview.status(entry))
            .unwrap_or_default();
        let installed = status.installed.clone().unwrap_or_default();
        let versions = match &status.update {
            Some(update) => format!("v{installed} → v{update}"),
            None => format!("v{installed}"),
        };
        let size = status.update.as_ref().and(status.download_bytes);
        let size = size.map(|bytes| {
            transfer::size(bytes, self.preferences.language.starts_with("pt"))
        });
        let failed = self.hub.queue.failed(&id);
        // Without the margins, the icon and the widest button.
        let text_width = (width - 32. - ICON - 14. - 190.).max(160.);
        let notes = entry
            .presentation
            .as_ref()
            .and_then(|page| page.changes.first())
            .and_then(|change| localized(&change.notes, &self.preferences.language))
            .map(|notes| notes.join(" "))
            .unwrap_or_default();
        let picture = entry.presentation.as_ref().and_then(|page| page.icon.as_deref());
        let picture = self.hub_addon_icon(&id, picture, ICON, cx);
        let button = self.hub_update_button(&id, status.update.is_some(), cx);
        let danger = rgb(if p.light { 0xb42318 } else { 0xff8d8d });
        self.hub_base_control(
            format!("hub-update-row-{id}"),
            String::new(),
            Action::Details(id),
            true,
            cx,
        )
        .w_full()
        .h_auto()
        .min_h(px(82.))
        .px(px(16.))
        .py(px(14.))
        .gap(px(14.))
        .justify_start()
        .rounded(px(16.))
        .border_color(p.line)
        .bg(p.card)
        .backdrop_blur(px(p.page_blur))
        .hover(move |d| d.bg(rgb(p.surface)))
        .child(picture)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_x(px(10.))
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_weight(FontWeight::BOLD)
                                .child(entry.manifest.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.accent))
                                .child(versions),
                        )
                        .children(size.map(|size| {
                            div().text_size(px(12.)).text_color(rgb(p.muted)).child(size)
                        })),
                )
                .children((!notes.is_empty()).then(|| {
                    let size = px(NOTES);
                    let lines =
                        typography::clamp(&notes, 2, px(text_width), size, FontWeight::NORMAL, cx);
                    div()
                        .mt(px(3.))
                        .text_size(size)
                        .line_height(relative(1.45))
                        .whitespace_nowrap()
                        .text_color(rgb(p.muted))
                        .children(lines.into_iter().map(|line| div().child(line)))
                }))
                .children(failed.then(|| {
                    div()
                        .mt(px(3.))
                        .text_size(px(NOTES))
                        .text_color(danger)
                        .child(self.ht("update_failed"))
                })),
        )
        .child(button)
    }

    fn hub_update_button(&mut self, id: &str, outdated: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        if let Some(job) = self.hub.queue.job(id) {
            return self.hub_job_button(format!("hub-update-{id}"), id, job, cx).into_any_element();
        }
        if !outdated {
            return div()
                .debug_selector({
                    let selector = format!("hub-updated-{id}");
                    move || selector
                })
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(7.))
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(if p.light { 0x16a34a } else { 0x4ade80 }))
                .child(
                    icon(cx, "hub-checkcircle")
                        .size(px(16.))
                        .text_color(rgb(if p.light { 0x16a34a } else { 0x4ade80 })),
                )
                .child(self.ht("updated_state"))
                .into_any_element();
        }
        let label = self.ht(if self.hub.queue.failed(id) { "retry" } else { "update" });
        let accent = Hsla::from(rgb(p.accent));
        self.hub_base_control(
            format!("hub-update-{id}"),
            label,
            Action::Install(vec![id.into()]),
            false,
            cx,
        )
        .flex_shrink_0()
        .min_w(px(92.))
        .font_weight(FontWeight::SEMIBOLD)
        .bg(accent.opacity(0.16))
        .border_color(accent.opacity(0.4))
        .text_color(accent)
        .hover(move |d| d.bg(accent.opacity(0.26)))
        .into_any_element()
    }

    fn hub_up_to_date(&mut self, cx: &mut Context<Self>) -> Div {
        if !self.hub.searched.is_empty() {
            return self.hub_empty(cx);
        }
        let p = palette(cx);
        let checking = self.hub.catalog_refreshing;
        let mark = if checking {
            pelican_loading(cx, px(76.), self.preferences.reduce_motion).into_any_element()
        } else {
            let green = rgb(if p.light { 0x16a34a } else { 0x4ade80 });
            icon(cx, "hub-checkcircle").size(px(52.)).text_color(green).into_any_element()
        };
        let text = if checking { "checking_updates" } else { "all_up_to_date" };
        div()
            .debug_selector(|| "hub-up-to-date".into())
            .min_h(px(240.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(14.))
            .text_size(px(13.5))
            .text_color(rgb(p.muted))
            .child(mark)
            .child(self.ht(text))
    }
}
