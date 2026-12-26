//! Persistence boundary for browser-style game tabs. No game configuration is changed.
use super::{workspace::Tab, *};
use peligames_desktop::details_workspace::WorkspaceSnapshot;
impl Tab {
    fn storage_key(&self) -> String {
        match self {
            Self::Addon(id) => format!("addon:{id}"),
            Self::Core(tab) => match tab {
                GameTab::Home => "home",
                GameTab::Overview => "overview",
                GameTab::Options => "options",
                GameTab::Advanced => "advanced",
                GameTab::Reset => "reset",
                GameTab::Addon => "home",
            }
            .into(),
        }
    }
    fn from_storage(key: &str) -> Option<Self> {
        Some(Self::Core(match key {
            "home" => GameTab::Home,
            "overview" => GameTab::Overview,
            "performance" => return Some(Self::Addon("mangohud".into())),
            "options" => GameTab::Options,
            "advanced" => GameTab::Advanced,
            "reset" => GameTab::Reset,
            _ => {
                return key
                    .strip_prefix("addon:")
                    .filter(|id| !id.is_empty())
                    .map(|id| Self::Addon(id.into()));
            }
        }))
    }
}
impl Shell {
    fn detail_workspace_identity(&self) -> Option<String> {
        self.details_runtime
            .selected
            .as_ref()
            .map(crate::screens::library::model::identity)
    }
    pub(super) fn restore_detail_workspace(&mut self) {
        if self.details_runtime.workspace.restored {
            return;
        }
        self.details_runtime.workspace.restored = true;
        let Some(key) = self.detail_workspace_identity() else {
            return;
        };
        let Some(saved) = self.preferences.details_workspaces.get(&key).cloned() else {
            return;
        };
        self.details_runtime
            .workspace
            .open(Tab::Core(GameTab::Home));
        for tab in saved
            .opened
            .iter()
            .filter_map(|key| Tab::from_storage(key))
            .filter(|tab| !matches!(tab, Tab::Core(core) if super::workspace::is_home_subtab(*core)))
        {
            self.details_runtime.workspace.open(tab);
        }
        match saved.selected.as_str() {
            "home" => {
                self.tab = GameTab::Home;
                self.details_runtime.home_section = super::workspace_home::HomeSection::Addons;
            }
            "overview" => {
                self.tab = GameTab::Home;
                self.details_runtime.home_section = super::workspace_home::HomeSection::Overview;
            }
            "options" => {
                self.tab = GameTab::Home;
                self.details_runtime.home_section = super::workspace_home::HomeSection::Options;
                self.details_runtime.settings.options_category =
                    super::settings_state::OptionsCategory::Execution;
            }
            "advanced" => {
                self.tab = GameTab::Home;
                self.details_runtime.home_section = super::workspace_home::HomeSection::Options;
                self.details_runtime.settings.options_category =
                    super::settings_state::OptionsCategory::Advanced;
            }
            "reset" => {
                self.tab = GameTab::Home;
                self.details_runtime.home_section = super::workspace_home::HomeSection::Reset;
            }
            key => {
                if let Some(tab) = Tab::from_storage(key)
                    .filter(|tab| self.details_runtime.workspace.opened.contains(tab))
                {
                    match tab {
                        Tab::Core(tab) => self.tab = tab,
                        Tab::Addon(id) => {
                            self.tab = GameTab::Addon;
                            self.details_runtime.workspace.addon = Some(id);
                        }
                    }
                }
            }
        }
    }
    pub(super) fn save_detail_workspace(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.detail_workspace_identity() else {
            return;
        };
        let selected = if self.tab == GameTab::Home {
            match self.details_runtime.home_section {
                super::workspace_home::HomeSection::Addons => "home".to_string(),
                super::workspace_home::HomeSection::Overview => "overview".to_string(),
                super::workspace_home::HomeSection::Options => {
                    if self.details_runtime.settings.options_category
                        == super::settings_state::OptionsCategory::Advanced
                    {
                        "advanced".to_string()
                    } else {
                        "options".to_string()
                    }
                }
                super::workspace_home::HomeSection::Reset => "reset".to_string(),
            }
        } else {
            self.selected_detail_tab().storage_key()
        };
        let snapshot = WorkspaceSnapshot {
            opened: self
                .details_runtime
                .workspace
                .opened
                .iter()
                .filter(|tab| !matches!(tab, Tab::Core(core) if super::workspace::is_home_subtab(*core)))
                .map(Tab::storage_key)
                .collect(),
            selected,
        };
        if self.preferences.details_workspaces.get(&key) == Some(&snapshot) {
            return;
        }
        let mut next = self.preferences.clone();
        next.details_workspaces.insert(key, snapshot);
        match self.services.save_preferences(&next) {
            Ok(()) => self.preferences = next,
            Err(error) => {
                self.message = Some(error);
                cx.notify();
            }
        }
    }
}
