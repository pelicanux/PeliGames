//! The card of one component: its state, the button that goes with it and, always in the same
//! order, what can be done besides.
use super::{text::Text, Operation, Status};
use crate::native_ui::{Control, StatusTone};
use std::path::Path;

const SEPARATOR: &str = " · ";

/// The one thing that the card says first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Missing,
    /// It is there, and the origin was never asked for a newer one.
    Installed,
    Current,
    Outdated,
    /// Being downloaded or repaired.
    Working(Operation),
    Failed,
}

pub struct Component<'a> {
    /// The beginning of the `id` of each button. See [`Operation::of`].
    pub id: &'a str,
    pub language: &'a str,
    pub title: &'a str,
    /// What it is for, in one sentence.
    pub text: &'a str,
    /// The version that is there, empty when it is not known. `None` when nothing is there.
    pub installed: Option<&'a str>,
    /// The newest version of the origin, as far as it is known.
    pub latest: Option<&'a str>,
    /// When the origin answered, in seconds since 1970.
    pub checked: Option<u64>,
    pub status: Status,
    pub folder: &'a Path,
    /// What the person confirms before the files are downloaded again.
    pub repair_question: &'a str,
    /// What the person confirms before the files are deleted.
    pub remove_question: &'a str,
    /// Other rows of the card, for what only this component has.
    pub details: Vec<Control>,
}

impl Component<'_> {
    pub fn state(&self) -> State {
        if let Some(operation) = self.status.working {
            return State::Working(operation);
        }
        if self.status.failed.is_some() {
            return State::Failed;
        }
        self.versions()
    }

    /// What the versions alone say.
    fn versions(&self) -> State {
        match (self.installed, self.latest) {
            (None, _) => State::Missing,
            (Some(_), None) => State::Installed,
            (Some(own), Some(latest)) if own == latest => State::Current,
            _ => State::Outdated,
        }
    }

    pub fn card(self) -> Control {
        let t = Text::of(self.language);
        let state = self.state();
        let (icon, tone, badge) = match state {
            State::Missing => ("download", StatusTone::Muted, t.missing),
            State::Installed => ("check", StatusTone::Success, t.installed),
            State::Current => ("check", StatusTone::Success, t.current),
            State::Outdated => ("update", StatusTone::Accent, t.outdated),
            State::Working(Operation::Repair) => ("hub-package", StatusTone::Accent, t.repairing),
            State::Working(_) => ("download", StatusTone::Accent, t.downloading),
            State::Failed => ("runner-warning", StatusTone::Danger, t.failed),
        };
        let mut body = vec![Control::StatusStrip {
            badge: badge.into(),
            detail: self.detail(t),
            success: matches!(state, State::Installed | State::Current),
            actions: Vec::new(),
        }];
        body.extend(self.message(t).map(|text| Control::Text {
            label: String::new(),
            text: text.into(),
        }));
        let actions = self.buttons(t);
        body.extend(self.details);
        Control::StatusCard {
            icon: icon.into(),
            tone,
            title: self.title.into(),
            subtitle: self.text.into(),
            body,
            actions,
        }
    }

    /// How the last operation ended.
    fn message<'a>(&'a self, t: &'a Text) -> Option<&'a str> {
        let status = &self.status;
        if let Some((_, reason)) = &status.failed {
            return Some(reason);
        }
        match (status.finished, status.cancelled) {
            (Some(Operation::Repair), _) => Some(t.repaired),
            (Some(_), _) => Some(t.downloaded),
            (None, Some(Operation::Download | Operation::Repair)) => Some(t.cancelled),
            _ => None,
        }
    }

    /// Which version is there, which one could be, and how recent that information is.
    fn detail(&self, t: &Text) -> String {
        let mut parts = Vec::new();
        let current = self.versions() == State::Current;
        if let Some(own) = self.installed.filter(|_| !current) {
            let known = Some(own).filter(|own| !own.is_empty());
            parts.push(format!("{} {}", t.in_use, known.unwrap_or(t.unknown)));
        }
        let news = match &self.status {
            status if status.checking => Some(t.checking),
            status if status.cancelled == Some(Operation::Check) => Some(t.check_cancelled),
            status if status.unanswered => Some(t.unanswered),
            _ => None,
        };
        let Some(latest) = self.latest else {
            let unknown = match self.checked {
                Some(_) => t.unpublished,
                None => t.not_checked,
            };
            parts.push(format!("{} {}", t.available, news.unwrap_or(unknown)));
            return parts.join(SEPARATOR);
        };
        let name = if current { t.version } else { t.available };
        parts.push(format!("{name} {latest}"));
        parts.extend(news.map(Into::into));
        if !self.status.checking {
            let moment = self.checked.map(|moment| t.since(moment));
            parts.extend(moment.map(|moment| format!("{} {moment}", t.checked)));
        }
        parts.join(SEPARATOR)
    }

    /// Only when there is something to get: a component that is up to date has none.
    fn main_button(&self, t: &Text) -> Option<Control> {
        let failed = matches!(self.status.failed, Some((Operation::Download, _)));
        let (icon, label) = match (self.versions(), self.latest) {
            _ if failed => ("repair", t.retry.to_owned()),
            (State::Missing, _) => ("download", t.download.to_owned()),
            (State::Outdated, Some(latest)) => ("update", format!("{} {latest}", t.update)),
            _ => return None,
        };
        Some(self.button(Operation::Download, icon, label, None))
    }

    /// All of them in one row: the main one, then the others always in the same order.
    fn buttons(&self, t: &Text) -> Vec<Control> {
        let mut buttons = Vec::from_iter(self.main_button(t));
        buttons.push(self.button(Operation::Check, "repair", t.check.into(), None));
        if self.installed.is_none() {
            return buttons;
        }
        let failed = matches!(self.status.failed, Some((Operation::Repair, _)));
        let (label, question) = if failed {
            (t.retry, None)
        } else {
            (t.repair, Some(self.repair_question))
        };
        let repair = Operation::Repair;
        buttons.push(self.button(repair, "hub-package", label.into(), question));
        buttons.push(Control::FolderButton {
            label: t.folder.into(),
            path: self.folder.into(),
        });
        let question = Some(self.remove_question);
        let remove = Operation::Remove;
        buttons.push(self.button(remove, "library-trash", t.remove.into(), question));
        buttons
    }

    fn button(
        &self,
        operation: Operation,
        icon: &str,
        label: String,
        question: Option<&str>,
    ) -> Control {
        let checking = operation == Operation::Check && self.status.checking;
        Control::LabeledButton {
            id: operation.id(self.id),
            label,
            icon: icon.into(),
            enabled: self.status.working.is_none() && !checking,
            danger: operation == Operation::Remove,
            quiet: false,
            stretch: false,
            confirmation: question.map(Into::into),
        }
    }
}
