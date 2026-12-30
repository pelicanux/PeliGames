//! Metadata and route mapping shared by pinned apps and the launcher grid.
use super::*;
use crate::navigation::{NavDestination, Route, SettingsPage};
use crate::screens::social::entry::ICON as COMMUNITY;

pub(crate) struct AppInfo {
    pub target: NavDestination,
    pub icon: &'static str,
    pub name: String,
    pub description: String,
}

impl Shell {
    /// What is not pinned to the dock and opens from its shortcuts.
    pub(crate) fn dock_unpinned(&self) -> Vec<DockApp> {
        let pinned = self.dock_entries();
        let apps = DockApp::ALL.into_iter();
        apps.filter(|app| !pinned.contains(&Entry::App(*app))).collect()
    }

    /// Name and description of the button of the shortcuts.
    pub(crate) fn dock_launcher_text(&self) -> [String; 2] {
        [
            self.dock_text("Atalhos", "Shortcuts"),
            self.dock_text("Abrir atalhos fora da dock", "Open unpinned shortcuts"),
        ]
    }

    /// The round drawing of a destination, or of the shortcuts when it is `dock-brand`. It is
    /// `grown` under the mouse, except for a photo, which would shake while its size changes.
    pub(crate) fn dock_badge(
        &self,
        drawing: &str,
        selected: bool,
        scale: f32,
        grown: f32,
        hover: f32,
        cx: &App,
    ) -> Div {
        use crate::widgets::icons::{dock_brand_icon, nav_icon};
        if drawing == COMMUNITY && let Some(photo) = self.community_photo(scale, hover, cx) {
            return photo;
        }
        let scale = scale * grown;
        if drawing == "dock-brand" {
            dock_brand_icon(cx, selected, scale * 1.20, hover, self.custom_dock_icon())
        } else {
            nav_icon(cx, drawing, selected, scale, hover, 0.)
        }
    }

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
            DockApp::Social => (
                NavDestination::Social,
                COMMUNITY,
                self.i18n.section("social", "title"),
                self.community_hint(),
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
