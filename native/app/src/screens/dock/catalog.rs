//! Metadata and route mapping shared by pinned apps and the launcher grid.
use super::*;
use crate::navigation::{NavDestination, Route, SettingsPage};

pub(crate) struct AppInfo {
    pub target: NavDestination,
    pub icon: &'static str,
    pub name: String,
    pub description: String,
}

impl Shell {
    pub(crate) fn dock_app_info(&self, app: DockApp) -> AppInfo {
        let modern = |key| self.i18n.modern(key);
        let (target, icon, name, description) = match app {
            DockApp::Library => (
                Route::Library.into(),
                "library",
                modern("library"),
                modern("backToGames"),
            ),
            DockApp::Install => (
                Route::Install.into(),
                "install",
                modern("install"),
                modern("installHint"),
            ),
            DockApp::Hub => (
                Route::AddonHub.into(),
                "addonStore",
                self.i18n.section("addons", "store"),
                self.i18n.section("addons", "categories"),
            ),
            DockApp::Settings => (
                NavDestination::Settings(SettingsPage::Tools),
                "settings",
                modern("settings"),
                self.i18n.section("preferences", "toolsHint"),
            ),
            DockApp::Discord => (
                Route::Discord.into(),
                "discord",
                "Discord".into(),
                modern("discordHint"),
            ),
            DockApp::Matrix => (
                Route::Community.into(),
                "matrix",
                modern("matrixChat"),
                modern("matrixHint"),
            ),
            DockApp::Support => (
                Route::Donate.into(),
                "donate",
                self.i18n.section("credits", "support"),
                self.dock_text(
                    "Apoie o projeto pelo LivePix",
                    "Support the project on LivePix",
                ),
            ),
            DockApp::Membership => (
                Route::Membership.into(),
                "youtube",
                modern("membership"),
                self.dock_text(
                    "Conheça as opções de membro no YouTube",
                    "View YouTube channel memberships",
                ),
            ),
            DockApp::Interface => (
                NavDestination::Settings(SettingsPage::Interface),
                "interface",
                modern("interfacePage"),
                modern("interfaceHint"),
            ),
            DockApp::Protons => (
                NavDestination::Settings(SettingsPage::Protons),
                "proton",
                "Proton".into(),
                modern("protonHint"),
            ),
            DockApp::Covers => (
                NavDestination::Settings(SettingsPage::Covers),
                "covers",
                modern("coversPage"),
                "SteamGridDB".into(),
            ),
            DockApp::Connections => (
                NavDestination::Settings(SettingsPage::Connections),
                "connections",
                modern("connectionsPage"),
                "Discord, Matrix".into(),
            ),
            DockApp::Storage => (
                NavDestination::Settings(SettingsPage::Storage),
                "disks",
                modern("disksPage"),
                modern("disksHint"),
            ),
        };
        AppInfo {
            target,
            icon,
            name,
            description,
        }
    }
}
