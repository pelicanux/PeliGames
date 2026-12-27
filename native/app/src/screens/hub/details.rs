//! Native, data-driven store pages matching the Flathub layout organization.
mod content;

use super::*;
use peligames_addon_kit::{catalog::Entry, storefront::localized};

#[derive(Default)]
pub(crate) struct State {
    pub selected: Option<String>,
    pub image: usize,
}

impl Shell {
    pub(super) fn hub_details(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let button = Hsla::from(rgb(p.tones.button));
        let Some(entry) = self.hub.overview.as_ref().and_then(|o| {
            o.entries()
                .into_iter()
                .find(|e| Some(&e.manifest.id) == self.hub.details.selected.as_ref())
        }) else {
            return div().child(self.ht("no_packages")).into_any_element();
        };
        let m = &entry.manifest;
        let page = entry.presentation.clone().unwrap_or_default();
        let pt = self.preferences.language.starts_with("pt");
        let status = self
            .hub
            .overview
            .as_ref()
            .map(|overview| overview.status(&entry))
            .unwrap_or_default();
        let working = self.hub.busy_id.as_ref() == Some(&m.id);
        let available = status.download_bytes.is_some();
        let mark = self.hub_addon_icon(&m.id, page.icon.as_deref(), 96., cx);
        let primary_url = page
            .links
            .first()
            .map(|l| l.url.clone())
            .unwrap_or_else(|| addon_project_url(m));
        let domain_label = primary_url
            .strip_prefix("https://")
            .unwrap_or(&primary_url)
            .trim_end_matches('/')
            .to_string();

        // Primary Install / Configure button + Trash button
        let mut primary_btn = if status.installed.is_some() {
            self.hub_raw_control(
                "hub-page-configure".into(),
                self.ht("configure"),
                Action::Configure(m.id.clone()),
                cx,
            )
            .child(icon(cx, "hub-settings").size(px(16.)))
            .when(!status.configurable, |d| d.opacity(0.4))
        } else {
            self.hub_raw_control(
                "hub-page-install".into(),
                self.ht(if working { "installing" } else { "install" }),
                if available {
                    Action::Install(m.id.clone())
                } else {
                    Action::Noop
                },
                cx,
            )
            .child(icon(cx, "hub-download").size(px(16.)))
            .when(!available, |d| d.opacity(0.4))
        };
        primary_btn = primary_btn
            .h(px(40.))
            .px(px(22.))
            .rounded(px(10.))
            .font_weight(FontWeight::SEMIBOLD)
            .bg(button)
            .border_color(button)
            .text_color(rgb(p.tones.foreground))
            .hover(move |d| d.bg(button.opacity(0.86)).border_color(button));

        let mut actions = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(10.))
            .child(primary_btn);

        if status.update.is_some() {
            actions = actions.child(
                self.hub_control(
                    "hub-page-update".into(),
                    self.ht("update"),
                    Action::Install(m.id.clone()),
                    cx,
                )
                .h(px(40.))
                .px(px(16.))
                .rounded(px(10.)),
            );
        }
        if status.installed.is_some() {
            if self.hub.confirming.contains(&m.id) {
                actions = actions.child(
                    div()
                        .relative()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .absolute()
                                .bottom(px(46.))
                                .right_0()
                                .text_size(px(12.))
                                .text_color(rgb(p.muted))
                                .whitespace_nowrap()
                                .child(self.ht("remove_confirm")),
                        )
                        .child(
                            self.hub_icon(
                                format!("hub-cancel-{}", m.id),
                                "hub-close",
                                self.ht("cancel"),
                                Action::CancelRemove(m.id.clone()),
                                cx,
                            )
                            .size(px(40.))
                            .rounded(px(10.)),
                        )
                        .child(
                            self.hub_icon(
                                format!("hub-confirm-{}", m.id),
                                "connection-check",
                                self.ht("confirm"),
                                Action::ConfirmRemove(m.id.clone()),
                                cx,
                            )
                            .size(px(40.))
                            .rounded(px(10.))
                            .text_color(rgb(0xff8080)),
                        ),
                );
            } else {
                actions = actions.child(
                    self.hub_icon(
                        format!("hub-remove-{}", m.id),
                        "hub-trash",
                        self.ht("uninstall"),
                        Action::Remove(m.id.clone()),
                        cx,
                    )
                    .size(px(40.))
                    .rounded(px(10.))
                    .text_color(rgb(0xff8a8a)),
                );
            }
        }

        // 1. Top Hero ( directly on page background, centered column )
        let hero_icon = div().flex_shrink_0().child(mark);

        let author_prefix = if pt { "de" } else { "by" };
        let verified_link = self
            .hub_link(
                "hub-page-verified-link".into(),
                domain_label,
                Action::Open(primary_url),
                cx,
            )
            .text_size(px(12.5))
            .text_color(rgb(p.accent))
            .child(
                icon(cx, "connection-check")
                    .size(px(14.))
                    .text_color(rgb(p.accent)),
            );

        let hero_header = div()
            .w_full()
            .max_w(px(860.))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(24.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(24.))
                    .flex_1()
                    .min_w(px(260.))
                    .child(hero_icon)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(5.))
                            .child(
                                div()
                                    .text_size(px(30.))
                                    .line_height(relative(1.15))
                                    .font_weight(FontWeight::BOLD)
                                    .child(m.name.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .text_color(rgb(p.muted))
                                    .child(format!("{author_prefix} {}", m.author)),
                            )
                            .child(div().mt(px(2.)).child(verified_link)),
                    ),
            )
            .child(actions);

        // 2. Metadata Pills Row (centered below Hero, no card box)
        let size_badge = if let Some(bytes) = status.download_bytes {
            format_transfer_bytes(bytes as f64)
        } else if status.installed.is_some() {
            self.ht("installed_filter")
        } else {
            "—".into()
        };
        let category_label = self.ht(peligames_desktop::addons::category(m));
        let status_value = if let Some(ver) = &status.installed {
            format!("v{ver}")
        } else {
            format!("v{}", m.version)
        };
        let badges = [
            (
                size_badge,
                if pt { "Download" } else { "Download" }.to_string(),
            ),
            (
                if pt { "Livre" } else { "Free" }.to_string(),
                m.license.clone(),
            ),
            (status_value, self.ht("version")),
            (
                category_label,
                if pt { "Categoria" } else { "Category" }.to_string(),
            ),
            (
                "Nativo .pg".into(),
                if pt { "Formato" } else { "Format" }.to_string(),
            ),
        ];
        let badges_row = div()
            .w_full()
            .max_w(px(860.))
            .mt(px(22.))
            .mb(px(14.))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_around()
            .gap(px(16.))
            .children(badges.into_iter().map(|(pill, caption)| {
                div()
                    .min_w(px(100.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(7.))
                    .child(
                        div()
                            .px(px(14.))
                            .py(px(5.))
                            .rounded_full()
                            .bg(rgba(0xffffff12))
                            .border_1()
                            .border_color(p.line)
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .whitespace_nowrap()
                            .child(pill),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(p.muted))
                            .whitespace_nowrap()
                            .child(caption),
                    )
            }));

        let mut body = div()
            .debug_selector(|| "hub-addon-details".into())
            .w_full()
            .min_w_0()
            .flex_shrink_0()
            .pt(px(8.))
            .pb(px(36.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(16.))
            .child(hero_header.flex_shrink_0())
            .child(badges_row.flex_shrink_0())
            .when(m.id == "mangohud", |hero| {
                let detected = self.hub.overview.as_ref().is_some_and(|hub| hub.mangohud_installed);
                let message = match (pt, detected) {
                    (true, true) => "MangoHud detectado. O Hub instala apenas o add-on de configuração.",
                    (true, false) => "MangoHud não detectado. Depois de instalar o add-on, abra Instalação para adicionar o componente ao sistema.",
                    (false, true) => "MangoHud detected. The Hub installs the configuration add-on only.",
                    (false, false) => "MangoHud was not detected. After installing the add-on, open Installation to add the system component.",
                };
                hero.child(div().text_size(px(13.)).text_color(rgb(p.muted)).child(message))
            });

        // Progress & error notices
        if let Some(progress) = self.hub.progress.as_ref().filter(|v| v.id == m.id) {
            let ratio = if progress.total > 0 {
                progress.downloaded as f32 / progress.total as f32
            } else {
                0.
            };
            body = body.child(
                div()
                    .w_full()
                    .max_w(px(760.))
                    .p(px(16.))
                    .rounded(px(14.))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.card)
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .child(format!(
                        "{} · {} / {}",
                        self.ht(pill::Work::new(Some(progress)).label()),
                        format_transfer_bytes(progress.downloaded as f64),
                        format_transfer_bytes(progress.total as f64)
                    ))
                    .child(
                        div()
                            .mt(px(8.))
                            .h(px(5.))
                            .rounded_full()
                            .bg(p.line)
                            .child(
                                div()
                                    .w(relative(ratio.clamp(0., 1.)))
                                    .h_full()
                                    .rounded_full()
                                    .bg(rgb(p.accent)),
                            ),
                    ),
            );
        }
        if let Some(error) = &self.hub.error {
            body = body.child(
                div()
                    .w_full()
                    .max_w(px(760.))
                    .p(px(14.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(rgba(0xf0808044))
                    .bg(rgba(0xf0808014))
                    .text_color(rgb(0xf08080))
                    .text_size(px(12.5))
                    .child(error.clone()),
            );
        }

        body.children(self.hub_gallery(&page, width, cx))
            .child(self.hub_column(&entry, &page, width, cx))
            .into_any_element()
    }
}
