//! Persistent dock layout. Permission to use a custom layout is checked by the shell.
pub mod launcher_icon;
mod stored;

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Position {
    #[default]
    Left,
    Right,
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LauncherIcon {
    #[default]
    #[serde(alias = "grid", alias = "gamepad")]
    PeliGames,
    /// The same drawing over the light stripes.
    PeliGamesLight,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum App {
    Library,
    Install,
    Hub,
    #[serde(alias = "tools")]
    Settings,
    Social,
    Discord,
    Matrix,
    Support,
    Membership,
    Interface,
    Protons,
    Covers,
    Connections,
    Storage,
}
impl App {
    pub const ALL: [Self; 14] = [
        Self::Library,
        Self::Install,
        Self::Hub,
        Self::Settings,
        Self::Social,
        Self::Discord,
        Self::Matrix,
        Self::Support,
        Self::Membership,
        Self::Interface,
        Self::Protons,
        Self::Covers,
        Self::Connections,
        Self::Storage,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    Play,
    PeliGames,
    Community,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Entry {
    App(App),
    Group(Group),
    Separator(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "stored::Stored", into = "stored::Stored")]
pub struct Preferences {
    pub position: Position,
    pub locked: bool,
    pub hover_expand: bool,
    pub launcher_icon: LauncherIcon,
    pub icon_size: u8,
    pub entries: Vec<Entry>,
    layout_version: u8,
}

impl Default for Preferences {
    fn default() -> Self {
        use App::*;
        Self {
            position: Position::Left,
            locked: false,
            hover_expand: true,
            launcher_icon: LauncherIcon::PeliGames,
            icon_size: 36,
            layout_version: 1,
            entries: vec![
                Entry::Group(Group::Play),
                Entry::App(Library),
                Entry::App(Install),
                Entry::App(Hub),
                Entry::Group(Group::Community),
                Entry::App(Social),
                Entry::App(Discord),
                Entry::App(Matrix),
                Entry::App(Support),
                Entry::App(Membership),
                Entry::Group(Group::PeliGames),
                Entry::App(Settings),
            ],
        }
    }
}

impl Preferences {
    pub(crate) fn migrate_initial_entries(&mut self) {
        use App::*;
        // Only replace the exact default from the first dock build.
        let known: Vec<_> =
            self.entries.iter().filter(|entry| **entry != Entry::App(Social)).collect();
        if matches!(
            known.as_slice(),
            [
                Entry::Group(Group::Play),
                Entry::App(Library),
                Entry::App(Install),
                Entry::Group(Group::PeliGames),
                Entry::App(Hub),
                Entry::App(Settings),
            ]
        ) {
            self.entries = Self::default().entries;
        }
    }

    pub fn contains(&self, app: App) -> bool {
        self.entries.contains(&Entry::App(app))
    }

    pub fn place(&mut self, app: App, before: usize) {
        let origin = self
            .entries
            .iter()
            .position(|entry| *entry == Entry::App(app));
        let mut slot = before.min(self.entries.len());
        if let Some(origin) = origin {
            self.entries.remove(origin);
            slot -= usize::from(origin < slot);
        }
        self.entries.insert(slot, Entry::App(app));
    }

    pub fn normalize(&mut self) {
        self.icon_size = self.icon_size.clamp(28, 44);
        let mut apps = BTreeSet::new();
        self.entries.truncate(64);
        self.entries.retain_mut(|entry| match entry {
            Entry::App(app) => apps.insert(*app),
            Entry::Group(_) => true,
            Entry::Separator(name) => {
                *name = name.trim().chars().take(48).collect();
                true
            }
        });
    }
}
