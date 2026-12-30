//! The panel that keeps only the games of some origins, with the rules of the filter that the
//! library has in the window.
use super::{
    FullScreen,
    line::{Choice, Line},
    metrics::Metrics,
};
use crate::{
    screens::library::{cards::library_launcher, model},
    state::Shell,
    widgets::{icons::icon_colored, palette},
};
use gpui::{prelude::*, *};

/// What the library calls not having a filter.
pub(super) const ALL: &str = "all";
const PREFIX: &str = "full-screen-filter-";

pub(super) fn lines(shell: &Shell, filter: &str, metrics: &Metrics, cx: &App) -> Vec<Line> {
    let choice = |value: &str, label: String, count: usize| {
        let icon = library_launcher(cx, value, metrics.of(20.)).unwrap_or_else(|| {
            let drawing = match value {
                ALL => "hub-grid",
                "Launchers" => "menu-gamepad",
                _ => "folder",
            };
            icon_colored(drawing, rgb(palette(cx).text)).size(metrics.px(20.)).into_any_element()
        });
        Line::Choice(Choice {
            id: format!("{PREFIX}{value}").into(),
            icon,
            label,
            note: count.to_string(),
            chosen: model::selected(filter, value),
            busy: None,
            line: None,
        })
    };
    let all = choice(ALL, shell.i18n.section("full-screen", "all"), shell.games.len());
    let origins = shell.origins();
    std::iter::once(all)
        .chain(origins.into_iter().map(|(name, count)| choice(&name, name.clone(), count)))
        .collect()
}

impl FullScreen {
    pub(super) fn filter(&mut self, id: &str) -> bool {
        let Some(value) = id.strip_prefix(PREFIX) else {
            return false;
        };
        self.library.filter = model::toggle_filter(&self.library.filter, value);
        self.library.restart();
        true
    }

    /// What the button that opens the panel says: which origin is shown, or how many.
    pub(super) fn filter_label(&self, cx: &App) -> String {
        let label = self.text("filter", cx);
        let filter = &self.library.filter;
        match filter.split('\u{1f}').count() {
            _ if filter == ALL => label,
            1 => format!("{label}: {filter}"),
            count => format!("{label}: {count}"),
        }
    }
}
