//! Native, data-driven store pages matching the Flathub layout organization.
use super::*;
use peligames_addon_kit::{catalog::Entry, storefront::localized};

#[derive(Default)]
pub(crate) struct State {
    pub selected: Option<String>,
    pub image: usize,
}

impl Shell {
    pub(super) fn hub_card(
        &mut self,
        entry: &Entry,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let m = &entry.manifest;
        let category = peligames_desktop::addons::category(m);
        let accent = Hsla::from(rgb(match category {
            "frame-generation" => 0x9b80e5,
            "captures" => 0x5abea8,
            _ => p.accent,
        }));
        let raw_text = entry
            .presentation
            .as_ref()
            .and_then(|pr| localized(&pr.summary, &self.preferences.language))
            .cloned()
            .unwrap_or_else(|| addon_description(m, &self.preferences.language));
        let version = self
            .hub
            .overview
            .as_ref()
            .and_then(|o| o.state.addons.get(&m.id))
            .and_then(|i| i.selected.clone())
            .unwrap_or_else(|| m.version.clone());
        let mark = self.hub_addon_icon(
            &m.id,
            entry.presentation.as_ref().and_then(|pr| pr.icon.as_deref()),
            44.,
            cx,
        );
        let title_el = self.addon_title_with_bubble(
            format!("hub-card-title-{}", m.id),
            m.name.clone(),
            cx,
        );
        let header = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(mark)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(title_el)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .mt(px(4.))
                            .text_size(px(10.08))
                            .text_color(rgb(p.muted))
                            .child(
                                div()
                                    .px(px(6.))
                                    .py(px(2.))
                                    .rounded(px(5.))
                                    .border_1()
                                    .border_color(accent.opacity(0.16))
                                    .bg(accent.opacity(0.05))
                                    .child(self.ht(category)),
                            )
                            .child(format!("v{version}")),
                    ),
            );
        self.hub_raw_control(
            format!("hub-card-{}", m.id),
            String::new(),
            Action::Details(m.id.clone()),
            cx,
        )
        .h(px(118.))
        .min_w_0()
        .p(px(12.))
        .rounded(px(14.))
        .border_1()
        .border_color(p.line)
        .bg(p.card)
        .hover(move |d| d.bg(p.card).border_color(accent.opacity(0.46)))
        .flex()
        .flex_col()
        .items_start()
        .justify_start()
        .child(header)
        .child(
            div()
                .w_full()
                .mt(px(8.))
                .flex_1()
                .line_clamp(2)
                .text_ellipsis()
                .text_size(px(12.))
                .line_height(relative(1.45))
                .text_color(rgb(p.muted))
                .child(raw_text),
        )
        .into_any_element()
    }

    pub(super) fn hub_details(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let Some(entry) = self.hub.overview.as_ref().and_then(|o| {
            o.entries()
                .into_iter()
                .find(|e| Some(&e.manifest.id) == self.hub.details.selected.as_ref())
        }) else {
            return div().child(self.ht("no_packages")).into_any_element();
        };
        let m = &entry.manifest;
        let page = entry.presentation.clone().unwrap_or_default();
        let language = self.preferences.language.clone();
        let pt = language.starts_with("pt");
        let installed = self
            .hub
            .overview
            .as_ref()
            .and_then(|o| o.state.addons.get(&m.id))
            .and_then(|a| a.selected.clone());
        let working = self.hub.busy_id.as_ref() == Some(&m.id);
        let artifact = self
            .hub
            .overview
            .as_ref()
            .and_then(|o| entry.artifacts.get(&o.platform));
        let available = artifact.is_some();
        let download_bytes = artifact.map(|a| a.bytes).unwrap_or(0);
        let configure = self.hub.overview.as_ref().is_some_and(|o| {
            o.contributions.iter().any(|c| {
                c.id == m.id
                    && c.contribution.target == peligames_addon_kit::manifest::Target::Settings
            })
        });
        let mark = self.hub_addon_icon(&m.id, page.icon.as_deref(), 96., cx);
        let summary = localized(&page.summary, &language)
            .cloned()
            .unwrap_or_else(|| addon_description(m, &language));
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
        let mut primary_btn = if installed.is_some() {
            self.hub_raw_control(
                "hub-page-configure".into(),
                self.ht("configure"),
                Action::Configure(m.id.clone()),
                cx,
            )
            .child(icon(cx, "hub-settings").size(px(16.)))
            .when(!configure, |d| d.opacity(0.4))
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
            .bg(rgb(p.accent))
            .border_color(rgb(p.accent))
            .text_color(rgb(0x0b0e17))
            .hover(move |d| d.bg(accent.opacity(0.86)).border_color(accent));

        let mut actions = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(10.))
            .child(primary_btn);

        if installed.as_deref().is_some_and(|v| v != m.version) && available {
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
        if installed.is_some() {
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
        let size_badge = if download_bytes > 0 {
            format_transfer_bytes(download_bytes as f64)
        } else if installed.is_some() {
            self.ht("installed_filter")
        } else {
            "—".into()
        };
        let category_label = self.ht(peligames_desktop::addons::category(m));
        let status_value = if let Some(ver) = &installed {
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
                let message = match (self.preferences.language.starts_with("pt"), detected) {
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
                        self.ht(progress.phase),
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

        // 3. Wide Screenshot / Preview Band (like Flathub's colored showcase band)
        if !page.screenshots.is_empty() {
            let count = page.screenshots.len();
            let index = self.hub.details.image.min(count - 1);
            let screenshot = &page.screenshots[index];
            let image = self.hub_picture(
                Some(&screenshot.image),
                (width - 140.).clamp(220., 680.),
                cx,
            );
            let dots = div()
                .mt(px(12.))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .children((0..count).map(|i| {
                    div()
                        .size(px(7.))
                        .rounded_full()
                        .bg(if i == index {
                            rgb(p.accent)
                        } else {
                            rgba(0xffffff38)
                        })
                }));
            let mut band = div()
                .w_full()
                .py(px(28.))
                .px(px(24.))
                .rounded(px(18.))
                .bg(accent.opacity(0.14))
                .border_1()
                .border_color(accent.opacity(0.22))
                .flex()
                .flex_col()
                .items_center()
                .child(
                    div()
                        .w_full()
                        .max_w(px(860.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(16.))
                        .child(
                            self.hub_control(
                                "hub-picture-previous".into(),
                                "‹".into(),
                                Action::Picture(-1),
                                cx,
                            )
                            .size(px(36.))
                            .rounded_full(),
                        )
                        .child(image)
                        .child(
                            self.hub_control(
                                "hub-picture-next".into(),
                                "›".into(),
                                Action::Picture(1),
                                cx,
                            )
                            .size(px(36.))
                            .rounded_full(),
                        ),
                )
                .child(dots);
            if let Some(caption) = localized(&screenshot.caption, &language) {
                band = band.child(
                    div()
                        .mt(px(8.))
                        .text_size(px(12.))
                        .text_color(rgb(p.muted))
                        .child(caption.clone()),
                );
            }
            body = body.child(band);
        }

        // 4. Centered Content Column (Summary + Bullet points + Changelog card + Links table)
        let col_w = width.min(760.).max(240.);
        let bullet_w = (col_w - 26.).max(160.);
        let note_w = (col_w - 64.).max(140.);
        let mut column = div()
            .w(px(col_w))
            .flex_shrink_0()
            .mt(px(2.))
            .flex()
            .flex_col()
            .gap(px(16.));

        // Summary headline + description paragraphs + bullet list (directly on background, like Flathub)
        let desc_lines = localized(&page.description, &language)
            .cloned()
            .unwrap_or_else(|| vec![m.summary.clone()]);
        let req_lines = localized(&page.requirements, &language)
            .cloned()
            .unwrap_or_default();

        let mut prose = div()
            .w(px(col_w))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .w(px(col_w))
                    .text_size(px(19.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(relative(1.35))
                    .child(summary),
            );
        if let Some(first) = desc_lines.first() {
            prose = prose.child(
                div()
                    .w(px(col_w))
                    .text_size(px(13.5))
                    .line_height(relative(1.65))
                    .text_color(rgb(p.muted))
                    .child(first.clone()),
            );
        }
        let bullets: Vec<String> = desc_lines
            .into_iter()
            .skip(1)
            .chain(req_lines)
            .collect();
        if !bullets.is_empty() {
            prose = prose.child(
                div()
                    .w(px(col_w))
                    .pl(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .children(bullets.into_iter().map(|item| {
                        div()
                            .w_full()
                            .flex()
                            .items_start()
                            .gap(px(10.))
                            .text_size(px(13.2))
                            .line_height(relative(1.55))
                            .text_color(rgb(p.muted))
                            .child(div().flex_shrink_0().text_color(rgb(p.accent)).child("•"))
                            .child(div().w(px(bullet_w)).child(item))
                    })),
            );
        }
        column = column.child(prose).child(self.hub_addon_support(m, cx));

        // 5. "Mudanças na versão X.Y.Z" Box
        let release_version = page
            .changes
            .first()
            .map(|r| r.version.clone())
            .unwrap_or_else(|| m.version.clone());
        let release_notes = page
            .changes
            .first()
            .and_then(|r| localized(&r.notes, &language))
            .cloned()
            .unwrap_or_else(|| {
                vec![if pt {
                    "Nenhum registro de alterações fornecido".into()
                } else {
                    "No changelog provided".into()
                }]
            });
        let changes_card = div()
            .w(px(col_w))
            .flex_shrink_0()
            .p(px(20.))
            .rounded(px(14.))
            .border_1()
            .border_color(p.line)
            .bg(p.card)
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(px(15.5))
                            .font_weight(FontWeight::BOLD)
                            .child(format!(
                                "{} {}",
                                self.ht("release_changes"),
                                release_version
                            )),
                    )
                    .child(
                        div()
                            .px(px(10.))
                            .py(px(3.))
                            .rounded_full()
                            .bg(rgba(0x00000045))
                            .text_size(px(11.))
                            .text_color(rgb(p.muted))
                            .child(format!("v{release_version}")),
                    ),
            )
            .children(release_notes.into_iter().map(|note| {
                div()
                    .w_full()
                    .pl(px(6.))
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .text_size(px(13.))
                    .line_height(relative(1.55))
                    .text_color(rgb(p.muted))
                    .child(div().flex_shrink_0().text_color(rgb(p.muted)).child("•"))
                    .child(div().w(px(note_w)).child(note))
            }));
        column = column.child(changes_card);

        // 6. "Links" stacked rows table (Site do projeto, Relatar um problema, Manifesto/Código)
        let mut links_table = div()
            .w_full()
            .flex_shrink_0()
            .rounded(px(14.))
            .border_1()
            .border_color(p.line)
            .bg(p.card)
            .flex()
            .flex_col();

        for (index, link) in page.links.iter().enumerate() {
            let label = localized(&link.label, &language)
                .cloned()
                .unwrap_or_else(|| link.url.clone());
            let row_icon = if index == 0 {
                "connection-platform"
            } else {
                "hub-puzzle"
            };
            links_table = links_table.child(
                self.hub_raw_control(
                    format!("hub-page-link-{index}"),
                    String::new(),
                    Action::Open(link.url.clone()),
                    cx,
                )
                .w_full()
                .h(px(64.))
                .flex_shrink_0()
                .px(px(18.))
                .rounded_none()
                .border_0()
                .when(index + 1 < page.links.len(), |d| d.border_b_1().border_color(p.line))
                .bg(transparent_black())
                .hover(|d| d.bg(rgba(0xffffff0a)))
                .justify_between()
                .items_center()
                .gap(px(14.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(14.))
                        .child(icon(cx, row_icon).size(px(17.)).text_color(rgb(p.muted)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text))
                                        .child(label),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(rgb(p.muted))
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .child(link.url.clone()),
                                ),
                        ),
                )
                .child(
                    icon(cx, "hub-externallink")
                        .size(px(14.))
                        .text_color(rgb(p.muted)),
                ),
            );
        }

        let links_section = div()
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .text_size(px(15.5))
                    .font_weight(FontWeight::BOLD)
                    .child(self.ht("links")),
            )
            .child(links_table);

        if !page.links.is_empty() {
            column = column.child(links_section);
        }
        body = body.child(column);
        body.into_any_element()
    }

    fn hub_addon_support(
        &mut self,
        addon: &peligames_addon_kit::manifest::Manifest,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = palette(cx);
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .rounded(px(14.))
            .border_1()
            .border_color(p.line)
            .bg(p.card)
            .p(px(14.))
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(15.5))
                    .child(self.ht("integration_support")),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.ht("integration_support_action")),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .line_height(relative(1.55))
                    .text_color(rgb(p.muted))
                    .child(self.ht("integration_support_description")),
            )
            .when(addon.author == "PeliGames contributors", |d| {
                d.child(
                    div().flex().child(
                        self.hub_raw_control(
                            "hub-page-report".into(),
                            self.ht("integration_report"),
                            Action::Report(addon.id.clone()),
                            cx,
                        )
                        .h(px(32.))
                        .gap(px(7.))
                        .child(icon(cx, "hub-right").size(px(14.))),
                    ),
                )
            })
    }
}
