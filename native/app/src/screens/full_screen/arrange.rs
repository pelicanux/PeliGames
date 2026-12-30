//! The panel where the person puts, takes away and orders the titles of the top.
use super::{Event, FullScreen, line::{Choice, Line}};
use crate::{state::Shell, widgets::{icons::icon_colored, palette}};
use gpui::{prelude::*, *};
use peligames_desktop::full_screen::{Preferences, Title};

const ADVANCE: &str = "full-screen-advance-";
const REMOVE: &str = "full-screen-remove-";
const ADD: &str = "full-screen-add-";
const RESTORE: &str = "full-screen-restore";

/// A change to the titles.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Change {
    Advance(Title),
    Remove(Title),
    Add(Title),
    Restore,
}

impl Change {
    pub fn apply(&self, chosen: &mut Preferences) {
        match self {
            Self::Advance(title) => chosen.advance(title),
            Self::Remove(title) => chosen.remove(title),
            Self::Add(title) => chosen.add(title.clone()),
            Self::Restore => chosen.restore(),
        }
    }

    fn of_id(id: &str) -> Option<Self> {
        let title = |prefix| id.strip_prefix(prefix).map(|name| Title::from(name.to_owned()));
        title(ADVANCE)
            .map(Self::Advance)
            .or_else(|| title(REMOVE).map(Self::Remove))
            .or_else(|| title(ADD).map(Self::Add))
            .or_else(|| (id == RESTORE).then_some(Self::Restore))
    }
}

pub(super) fn lines(shell: &Shell, cx: &App) -> Vec<Line> {
    let chosen = &shell.preferences.full_screen;
    let titles = chosen.titles();
    let id = |prefix: &str, title: &Title| -> SharedString {
        format!("{prefix}{}", String::from(title.clone())).into()
    };
    let mut lines: Vec<_> = titles
        .iter()
        .enumerate()
        .map(|(index, title)| {
            let up = (index > 0).then(|| (id(ADVANCE, title), "chevronUp"));
            let remove = (titles.len() > 1).then(|| (id(REMOVE, title), "close"));
            Line::Entry {
                label: shell.title_name(title),
                buttons: up.into_iter().chain(remove).collect(),
            }
        })
        .collect();
    let stores = shell.origins().into_keys().map(Title::Store);
    let missing: Vec<_> = Preferences::STANDARD
        .into_iter()
        .chain(stores)
        .filter(|title| !titles.contains(title))
        .collect();
    let choice = |id, icon, label| Line::Choice(Choice {
        id,
        icon: icon_colored(icon, rgb(palette(cx).muted)).size(px(18.)).into_any_element(),
        label,
        note: String::new(),
        chosen: false,
        busy: None,
        line: None,
    });
    if !missing.is_empty() {
        lines.push(Line::Heading(shell.i18n.section("full-screen", "add")));
        lines.extend(
            missing.iter().map(|title| choice(id(ADD, title), "plus", shell.title_name(title))),
        );
    }
    if !chosen.is_standard() {
        lines.push(Line::Heading(String::new()));
        let label = shell.i18n.section("full-screen", "restore");
        lines.push(choice(RESTORE.into(), "installer-back", label));
    }
    lines
}

impl FullScreen {
    pub(super) fn arrange(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let change = Change::of_id(id);
        let known = change.is_some();
        if let Some(change) = change {
            cx.emit(Event::Arrange(change));
        }
        known
    }
}
