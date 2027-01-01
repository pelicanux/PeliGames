//! What the page of an add-on tells below its header: screenshots, texts, changes and links.
use super::*;
use peligames_addon_kit::{manifest::Manifest, storefront::Presentation};

impl Shell {
    /// The band of screenshots, when the store page has any.
    pub(super) fn hub_gallery(
        &mut self,
        page: &Presentation,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if page.screenshots.is_empty() {
            return None;
        }
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let text = Hsla::from(rgb(p.text));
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
                        accent
                    } else {
                        text.opacity(0.22)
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
        if let Some(caption) = localized(&screenshot.caption, &self.preferences.language) {
            band = band.child(
                div()
                    .mt(px(8.))
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .child(caption.clone()),
            );
        }
        Some(band)
    }

    /// The centered column of texts and links.
    pub(super) fn hub_column(
        &mut self,
        entry: &Entry,
        page: &Presentation,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let width = width.clamp(240., 760.);
        div()
            .w(px(width))
            .flex_shrink_0()
            .mt(px(2.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(self.hub_story(entry, page, width, cx))
            .child(self.hub_addon_support(&entry.manifest, cx))
            .child(self.hub_changes(&entry.manifest, page, width, cx))
            .children(self.hub_links(page, cx))
    }

    /// Headline, description and requirements.
    fn hub_story(&self, entry: &Entry, page: &Presentation, width: f32, cx: &App) -> Div {
        let p = palette(cx);
        let language = &self.preferences.language;
        let desc_lines = localized(&page.description, language)
            .cloned()
            .unwrap_or_else(|| vec![entry.manifest.summary.clone()]);
        let req_lines = localized(&page.requirements, language)
            .cloned()
            .unwrap_or_default();

        let mut prose = div()
            .w(px(width))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .w(px(width))
                    .text_size(px(19.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(relative(1.35))
                    .child(self.hub_summary(entry)),
            );
        if let Some(first) = desc_lines.first() {
            prose = prose.child(
                div()
                    .w(px(width))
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
                    .w(px(width))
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
                            .child(div().w(px((width - 26.).max(160.))).child(item))
                    })),
            );
        }
        prose
    }

    fn hub_changes(&self, manifest: &Manifest, page: &Presentation, width: f32, cx: &App) -> Div {
        let p = palette(cx);
        let pt = self.preferences.language.starts_with("pt");
        let release_version = page
            .changes
            .first()
            .map(|r| r.version.clone())
            .unwrap_or_else(|| manifest.version.clone());
        let release_notes = page
            .changes
            .first()
            .and_then(|r| localized(&r.notes, &self.preferences.language))
            .cloned()
            .unwrap_or_else(|| {
                vec![if pt {
                    "Nenhum registro de alterações fornecido".into()
                } else {
                    "No changelog provided".into()
                }]
            });
        div()
            .w(px(width))
            .flex_shrink_0()
            .p(px(20.))
            .rounded(px(14.))
            .border_1()
            .border_color(p.line)
            .bg(p.card)
            .backdrop_blur(px(p.page_blur))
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
                            .bg(p.card2)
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
                    .child(div().w(px((width - 64.).max(140.))).child(note))
            }))
    }

    fn hub_links(&mut self, page: &Presentation, cx: &mut Context<Self>) -> Option<Div> {
        if page.links.is_empty() {
            return None;
        }
        let p = palette(cx);
        let over = Hsla::from(rgb(p.text)).opacity(0.04);
        let mut links_table = div()
            .w_full()
            .flex_shrink_0()
            .rounded(px(14.))
            .border_1()
            .border_color(p.line)
            .bg(p.card)
            .backdrop_blur(px(p.page_blur))
            .flex()
            .flex_col();

        for (index, link) in page.links.iter().enumerate() {
            let label = localized(&link.label, &self.preferences.language)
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
                .hover(move |d| d.bg(over))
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

        Some(div()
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
            .child(links_table))
    }

    fn hub_addon_support(
        &mut self,
        addon: &Manifest,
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
            .backdrop_blur(px(p.page_blur))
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
