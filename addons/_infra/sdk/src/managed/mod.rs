//! What an add-on downloads and keeps, shown the same way in every add-on: whether it is
//! there, which version, whether there is a newer one, and what can be done about it.
//!
//! [`Component::card`] is made of ordinary controls, so any PeliGames can draw it. See
//! `docs/components.md`.
mod activity;
mod card;
mod origin;
#[cfg(feature = "jobs")]
mod run;
#[cfg(test)]
mod tests;
mod text;
mod versions;

pub use activity::{Activity, Status, Work};
pub use card::{Component, Particular, State};
#[cfg(feature = "origin-fixture")]
pub use origin::Shelf;
pub use origin::{get_all, Answer, Arrived, File, Origin};
pub use versions::Versions;

/// What a person can do with a component. Each one is a button of its card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Gets the newest version, for the first time or as an update.
    Download,
    /// Asks the origin for the newest version, without downloading it.
    Check,
    /// Downloads the version in use again.
    Repair,
    Remove,
    /// Stops the download, the repair or the check in progress. PeliGames shows it in the button
    /// that started the work, so the card has none.
    Cancel,
}

impl Operation {
    const ALL: [Self; 5] = [
        Self::Download,
        Self::Check,
        Self::Repair,
        Self::Remove,
        Self::Cancel,
    ];

    fn suffix(self) -> &'static str {
        match self {
            Self::Download => ".download.primary",
            Self::Check => ".check",
            Self::Repair => ".repair",
            Self::Remove => ".remove",
            Self::Cancel => ".cancel",
        }
    }

    /// The `id` of the button of `component`.
    pub fn id(self, component: &str) -> String {
        format!("{component}{}", self.suffix())
    }

    /// The component and the operation of a button, from the `id` that `native.action` brings.
    pub fn of(id: &str) -> Option<(&str, Self)> {
        Self::ALL.into_iter().find_map(|operation| {
            let component = id.strip_suffix(operation.suffix())?;
            (!component.is_empty()).then_some((component, operation))
        })
    }
}
