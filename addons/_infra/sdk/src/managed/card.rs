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
    /// It is there with files missing.
    Incomplete,
    /// Being downloaded or repaired.
    Working(Operation),
    Failed,
}

/// What sets a component apart from the others. The default is one like any other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Particular {
    /// Files are missing: the card asks for a repair.
    pub incomplete: bool,
    /// The add-on itself says which version to use: there is no origin to ask for a newer one,
    /// so the card does not offer to check. Put that version in [`Component::latest`].
    pub fixed: bool,
    /// Something in use needs the files: they are not offered to be removed.
    pub in_use: bool,
    /// Nothing can be changed now, such as while a game that uses it is open.
    pub locked: bool,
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
        self.state_of(Particular::default())
    }

    fn state_of(&self, own: Particular) -> State {
        if let Some(operation) = self.status.working {
            return State::Working(operation);
        }
        if self.status.failed.is_some() {
            return State::Failed;
        }
        match self.versions() {
            State::Installed | State::Current if own.incomplete => State::Incomplete,
            // Without an origin, nobody knows whether there is a newer one.
            State::Current if own.fixed => State::Installed,
            state => state,
        }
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
        self.card_of(Particular::default())
    }

    /// The card of a component with something of its own.
    pub fn card_of(self, own: Particular) -> Control {
        let t = Text::of(self.language);
        let state = self.state_of(own);
        let (icon, tone, badge) = match state {
            State::Missing => ("download", StatusTone::Muted, t.missing),
            State::Installed => ("check", StatusTone::Success, t.installed),
            State::Current => ("check", StatusTone::Success, t.current),
            State::Outdated => ("update", StatusTone::Accent, t.outdated),
            State::Incomplete => ("runner-warning", StatusTone::Danger, t.incomplete),
            State::Working(Operation::Repair) => ("hub-package", StatusTone::Accent, t.repairing),
            State::Working(_) => ("download", StatusTone::Accent, t.downloading),
            State::Failed => ("runner-warning", StatusTone::Danger, t.failed),
        };
        let mut body = vec![Control::StatusStrip {
            badge: badge.into(),
            detail: self.detail(t, own),
            success: matches!(state, State::Installed | State::Current),
            actions: Vec::new(),
        }];
        body.extend(self.message(t).map(|text| Control::Text {
            label: String::new(),
            text: text.into(),
        }));
        let actions = self.buttons(t, own);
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
    fn detail(&self, t: &Text, own: Particular) -> String {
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
        // "Available" is what an origin answers.
        let named = current || own.fixed;
        let name = if named { t.version } else { t.available };
        parts.push(format!("{name} {latest}"));
        if own.fixed {
            parts.push(t.fixed.into());
            return parts.join(SEPARATOR);
        }
        parts.extend(news.map(Into::into));
        if !self.status.checking {
            let moment = self.checked.map(|moment| t.since(moment));
            parts.extend(moment.map(|moment| format!("{} {moment}", t.checked)));
        }
        parts.join(SEPARATOR)
    }

    /// Only when there is something to get: a component that is up to date has none.
    fn main_button(&self, t: &Text, own: Particular) -> Option<Control> {
        let failed = matches!(self.status.failed, Some((Operation::Download, _)));
        let (icon, label) = match (self.versions(), self.latest) {
            _ if failed => ("repair", t.retry.to_owned()),
            (State::Missing, _) => ("download", t.download.to_owned()),
            (State::Outdated, Some(latest)) => ("update", format!("{} {latest}", t.update)),
            _ => return None,
        };
        Some(self.button(own, Operation::Download, icon, label, None))
    }

    /// All of them in one row: the main one, then the others always in the same order.
    fn buttons(&self, t: &Text, own: Particular) -> Vec<Control> {
        let mut buttons = Vec::from_iter(self.main_button(t, own));
        // Incomplete files without a newer version: the repair is the main one.
        let repair_first = own.incomplete && buttons.is_empty();
        if repair_first {
            buttons.push(self.repair_button(t, own));
        }
        if !own.fixed {
            buttons.push(self.button(own, Operation::Check, "repair", t.check.into(), None));
        }
        if self.installed.is_none() {
            return buttons;
        }
        if !repair_first {
            buttons.push(self.repair_button(t, own));
        }
        buttons.push(Control::FolderButton {
            label: t.folder.into(),
            path: self.folder.into(),
        });
        if !own.in_use {
            let question = Some(self.remove_question);
            let remove = Operation::Remove;
            buttons.push(self.button(own, remove, "library-trash", t.remove.into(), question));
        }
        buttons
    }

    fn repair_button(&self, t: &Text, own: Particular) -> Control {
        let failed = matches!(self.status.failed, Some((Operation::Repair, _)));
        let label = if failed { t.retry } else { t.repair };
        // Whoever has incomplete files or has just tried does not need to be asked.
        let question = (!failed && !own.incomplete).then_some(self.repair_question);
        self.button(
            own,
            Operation::Repair,
            "hub-package",
            label.into(),
            question,
        )
    }

    fn button(
        &self,
        own: Particular,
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
            enabled: self.status.working.is_none() && !checking && !own.locked,
            danger: operation == Operation::Remove,
            quiet: false,
            stretch: false,
            confirmation: question.map(Into::into),
        }
    }
}
