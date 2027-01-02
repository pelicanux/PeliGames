//! The list of the Hub: community banner, featured add-ons, the grid and the notice at the end.
use super::*;
use crate::widgets::pelican_loading::pelican_loading;
use menus::CATEGORIES;
use peligames_addon_kit::catalog::Entry;
use peligames_desktop::addons::has_native_ui;

/// The content does not grow past this width.
pub(super) const MAX_WIDTH: f32 = 1240.;
const GAP: f32 = 16.;
const FEATURED: usize = 2;
/// From this many cards on, the whole catalog is shown by category.
const LARGE: usize = 13;

/// Columns of the grid. A single result keeps the size of a card, and a last row with a single
/// card is avoided by using three columns.
fn columns(width: f32, cards: usize) -> u16 {
    let fitting = ((width + GAP) / 280.).floor().clamp(1., 4.) as u16;
    if fitting == 4 && (cards <= 3 || cards % 4 == 1) {
        3
    } else {
        fitting
    }
}

fn card_width(width: f32, columns: u16) -> f32 {
    (width - GAP * (columns - 1) as f32) / columns as f32
}

/// The featured add-ons: the ones already chosen, so that no card moves after being installed,
/// or the first candidates and, without enough of them, the first of the list.
fn feature(chosen: &[String], listed: &[&str], candidates: &[&str]) -> Vec<String> {
    let kept = chosen.len() == FEATURED && chosen.iter().all(|id| listed.contains(&id.as_str()));
    if kept {
        chosen.to_vec()
    } else if listed.len() >= FEATURED {
        let rest = listed.iter().filter(|id| !candidates.contains(id));
        candidates.iter().chain(rest).take(FEATURED).map(|id| id.to_string()).collect()
    } else {
        Vec::new()
    }
}

impl Shell {
    /// What is seen until the list of add-ons is read.
    pub(crate) fn addons_loading(&self, cx: &App) -> Div {
        div()
            .py(px(28.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.))
            .text_color(rgb(palette(cx).muted))
            .child(pelican_loading(cx, px(76.), self.preferences.reduce_motion))
            .child(self.i18n.section("addons", "loading"))
    }

    /// Every add-on of the store.
    pub(super) fn hub_catalog(&self) -> Vec<Entry> {
        let mut entries = self
            .hub
            .overview
            .as_ref()
            .map(|overview| overview.entries())
            .unwrap_or_default();
        entries.retain(|entry| has_native_ui(&entry.manifest));
        entries
    }

    pub(super) fn hub_installed(&self, entry: &Entry) -> bool {
        self.hub
            .overview
            .as_ref()
            .and_then(|overview| overview.state.addons.get(&entry.manifest.id))
            .and_then(|addon| addon.versions.get(addon.selected.as_ref()?))
            .is_some_and(|version| has_native_ui(&version.manifest))
    }

    fn hub_query(&self, cx: &App) -> String {
        self.hub.search.read(cx).content.trim().to_lowercase()
    }

    /// The first page of the store, without any filter.
    pub(super) fn hub_browsing(&self, cx: &App) -> bool {
        self.hub.view == View::Explore && self.hub.category == "all" && self.hub_query(cx).is_empty()
    }

    /// The add-ons that pass the tab, the category and the search.
    pub(crate) fn hub_entries(&self, cx: &App) -> Vec<Entry> {
        let query = self.hub_query(cx);
        let mut entries = self.hub_catalog();
        entries.retain(|entry| {
            let manifest = &entry.manifest;
            let category = peligames_desktop::addons::category(manifest);
            (self.hub.category == "all" || self.hub.category == category)
                && (self.hub.view == View::Explore || self.hub_installed(entry))
                && [
                    manifest.name.as_str(),
                    &manifest.summary,
                    &self.hub_summary(entry),
                    &self.ht(category),
                ]
                .join("\n")
                .to_lowercase()
                .contains(&query)
        });
        entries
    }

    /// Takes the featured add-ons out of `entries`.
    fn take_featured(&mut self, entries: &mut Vec<Entry>) -> Vec<Entry> {
        let Some(overview) = &self.hub.overview else {
            return Vec::new();
        };
        let listed: Vec<_> = entries.iter().map(|e| e.manifest.id.as_str()).collect();
        let candidates: Vec<_> = entries
            .iter()
            .filter(|entry| {
                let status = overview.status(entry);
                status.installed.is_none() && status.download_bytes.is_some()
            })
            .map(|entry| entry.manifest.id.as_str())
            .collect();
        let chosen = feature(&self.hub.featured, &listed, &candidates);
        let (featured, rest) = std::mem::take(entries)
            .into_iter()
            .partition(|entry| chosen.contains(&entry.manifest.id));
        *entries = rest;
        self.hub.featured = chosen;
        featured
    }

    pub(super) fn hub_home(&mut self, width: f32, cx: &mut Context<Self>) -> Div {
        let browsing = self.hub_browsing(cx);
        let mut entries = self.hub_entries(cx);
        let mut page = div()
            .w(px(width))
            .mx_auto()
            .flex()
            .flex_col()
            .flex_shrink_0();
        if self.hub.import {
            page = page.child(self.hub_local(cx));
        }
        if browsing {
            page = page.child(self.hub_banner(width, cx));
        }
        if self.hub.overview.is_none() {
            if self.hub.overview_loading {
                page = page.child(self.addons_loading(cx));
            }
        } else if self.hub.view == View::Updates {
            page = page.child(self.hub_updates(width, cx));
        } else if entries.is_empty() {
            page = page.child(self.hub_empty(cx));
        } else {
            let featured = if browsing {
                self.take_featured(&mut entries)
            } else {
                Vec::new()
            };
            if !featured.is_empty() {
                let columns = if width < 560. { 1 } else { FEATURED as u16 };
                let card = card_width(width, columns);
                let cards: Vec<_> = featured
                    .iter()
                    .map(|entry| self.hub_card(entry, true, card, cx))
                    .collect();
                page = page
                    .child(self.hub_section(self.ht("featured"), None, browsing, cx))
                    .child(
                        div()
                            .debug_selector(|| "hub-featured".into())
                            .grid()
                            .grid_cols(columns)
                            .gap(px(GAP))
                            .children(cards),
                    );
            }
            for (index, (title, group)) in self
                .hub_groups(entries, !featured.is_empty(), cx)
                .into_iter()
                .enumerate()
            {
                let columns = columns(width, group.len());
                let card = card_width(width, columns);
                let cards: Vec<_> = group
                    .iter()
                    .map(|entry| self.hub_card(entry, false, card, cx))
                    .collect();
                page = page
                    .child(self.hub_section(title, Some(cards.len()), browsing || index > 0, cx))
                    .child(
                        div()
                            .grid()
                            .grid_cols(columns)
                            .gap(px(GAP))
                            .children(cards),
                    );
            }
        }
        page.child(self.hub_notice(cx))
    }

    /// The titled parts of the grid, with the add-ons that have an update first in each one.
    fn hub_groups(
        &self,
        mut entries: Vec<Entry>,
        featured: bool,
        cx: &App,
    ) -> Vec<(String, Vec<Entry>)> {
        if let Some(overview) = &self.hub.overview {
            entries.sort_by_key(|entry| overview.status(entry).update.is_none());
        }
        let whole = self.hub.category == "all" && self.hub_query(cx).is_empty();
        let mut groups = if whole && entries.len() >= LARGE {
            CATEGORIES[1..]
                .iter()
                .map(|category| {
                    let group = entries
                        .iter()
                        .filter(|e| peligames_desktop::addons::category(&e.manifest) == *category)
                        .cloned()
                        .collect();
                    (self.ht(category), group)
                })
                .collect()
        } else {
            let title = match self.hub.category.as_str() {
                "all" if featured => "more_addons",
                "all" if self.hub.view == View::Installed => "installed_filter",
                "all" => "all_addons",
                category => category,
            };
            vec![(self.ht(title), entries)]
        };
        groups.retain(|(_, group): &(String, Vec<Entry>)| !group.is_empty());
        groups
    }

    /// The first title of a filtered page stays next to the bar.
    fn hub_section(&self, title: String, count: Option<usize>, apart: bool, cx: &App) -> Div {
        div()
            .when(apart, |d| d.mt(px(24.)))
            .mb(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .children(count.map(|count| {
                div()
                    .text_size(px(11.5))
                    .text_color(rgb(palette(cx).muted))
                    .child(count.to_string())
            }))
    }

    pub(super) fn hub_empty(&mut self, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let searching = !self.hub_query(cx).is_empty();
        let (mark, text) = if searching {
            ("hub-search", "no_results")
        } else if self.hub.view != View::Explore {
            ("hub-puzzle", "no_installed")
        } else {
            ("hub-puzzle", "no_packages")
        };
        let browse = (self.hub.view != View::Explore && !searching).then(|| {
            self.hub_control(
                "hub-browse".into(),
                self.ht("browse"),
                Action::View(View::Explore),
                cx,
            )
            .rounded_full()
            .px(px(16.))
        });
        div()
            .min_h(px(180.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .text_color(rgb(p.muted))
            .text_size(px(12.8))
            .child(icon(cx, mark).size(px(36.)).text_color(rgb(p.muted)))
            .child(self.ht(text))
            .children(browse)
    }

    /// Who answers for the add-ons, with the way to report a problem of the Hub itself.
    fn hub_notice(&mut self, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let report = self
            .hub_link(
                "hub-report".into(),
                self.ht("report_hub"),
                Action::Report(String::new()),
                cx,
            )
            .text_color(rgb(p.accent))
            .underline();
        div()
            .debug_selector(|| "hub-notice".into())
            .mt(px(28.))
            .px(px(15.))
            .py(px(13.))
            .flex()
            .items_start()
            .gap(px(11.))
            .rounded(px(14.))
            .border_1()
            .backdrop_blur(px(palette(cx).page_blur))
            .border_color(p.line)
            .text_size(px(12.))
            .line_height(relative(1.6))
            .text_color(rgb(p.muted))
            .child(
                icon(cx, "hub-info")
                    .mt(px(3.))
                    .size(px(14.))
                    .flex_shrink_0()
                    .text_color(rgb(p.muted)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.ht("independence_notice"))
                    .child(div().flex().child(report)),
            )
    }

    /// Errors and the warning of the saved catalog, always in sight: what failed may be the
    /// action of a card far below.
    pub(super) fn hub_messages(&self, width: f32, cx: &App) -> Option<Div> {
        let light = palette(cx).light;
        let error = self.hub.error.as_ref().or(self.hub.overview_error.as_ref());
        let stale = self
            .hub
            .overview
            .as_ref()
            .is_some_and(|overview| overview.catalog_warning);
        let messages: Vec<_> = error
            .map(|error| (error.clone(), if light { 0xb42318 } else { 0xff8d8d }))
            .into_iter()
            .chain(stale.then(|| {
                let color = if light { 0x93540a } else { 0xffc17a };
                (self.ht("catalog_cache_invalid"), color)
            }))
            .map(|(text, color)| div().w_full().text_color(rgb(color)).child(text))
            .collect();
        (!messages.is_empty()).then(|| {
            div()
                .debug_selector(|| "hub-messages".into())
                .flex_shrink_0()
                .py(px(8.))
                .flex()
                .justify_center()
                .text_size(px(12.5))
                .child(div().w(px(width)).flex().flex_col().gap(px(4.)).children(messages))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn the_columns_follow_the_width_and_leave_no_card_alone() {
        for (width, cards, expected) in [
            (1240., 5, 3),
            (1240., 4, 4),
            (1240., 1, 3),
            (1240., 3, 3),
            (1240., 9, 3),
            (1240., 30, 4),
            (836., 5, 3),
            (836., 1, 3),
            (680., 5, 2),
            (636., 30, 2),
            (543., 5, 1),
            (200., 5, 1),
        ] {
            assert_eq!(columns(width, cards), expected, "{cards} cards in {width}");
        }
    }

    #[core::prelude::v1::test]
    fn the_featured_add_ons_are_two_and_stay_after_being_installed() {
        let listed = ["a", "b", "c"];
        assert!(feature(&[], &["a"], &["a"]).is_empty());
        // What is installed takes the places that are left.
        assert_eq!(feature(&[], &listed, &[]), ["a", "b"]);
        assert_eq!(feature(&[], &listed, &["b"]), ["b", "a"]);
        let chosen = feature(&[], &listed, &["a", "c"]);
        assert_eq!(chosen, ["a", "c"]);
        assert_eq!(feature(&chosen, &listed, &["b"]), chosen);
        // One of them left the catalog.
        assert_eq!(feature(&chosen, &["a", "b"], &["a", "b"]), ["a", "b"]);
    }
}
