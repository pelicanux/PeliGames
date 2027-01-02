//! Which add-ons take part in the game. Each one answers for itself, through its contribution to
//! the overview; the launcher only knows the choices that it keeps.
use super::*;
use peligames_addon_kit::{
    manifest::{Capability, Contribution, Manifest, Target},
    native_ui::{self, Action, Control},
};
use peligames_desktop::{DesktopServices, library::Sources};
use std::path::PathBuf;

/// The switch of an add-on, and what it receives to be turned off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TurnOff {
    id: String,
    value: String,
}

/// What an add-on tells about the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AddonStatus {
    pub id: String,
    /// Short, to be beside the name of the game.
    pub title: String,
    pub label: String,
    pub text: String,
    /// It is in the game and turned on.
    pub active: bool,
    /// What turns it off in the game, for who can be turned off from outside.
    pub turn_off: Option<TurnOff>,
}

impl AddonStatus {
    fn read(id: &str, title: &str, view: native_ui::View) -> Option<Self> {
        view.categories.into_iter().find_map(|category| {
            let active = category.enabled;
            let (mut said, mut turn_off) = (None, None);
            for control in category.sections.into_iter().flat_map(|section| section.controls) {
                match control {
                    Control::Text { label, text } if said.is_none() => said = Some((label, text)),
                    Control::Switch { id, off, checked: true, .. } => {
                        turn_off = Some(TurnOff { id, value: off });
                    }
                    _ => {}
                }
            }
            let (label, text) = said?;
            Some(Self { id: id.into(), title: title.into(), label, text, active, turn_off })
        })
    }
}

fn overview(addon: &Manifest) -> Option<&Contribution> {
    addon.contributions.iter().find(|it| it.target == Target::GameOverview)
}

/// What the add-ons are asked with.
pub(super) struct Question {
    pub host: DesktopServices,
    pub sources: Sources,
    pub game: LibraryGame,
    pub metadata: Metadata,
    pub language: String,
}

impl Question {
    /// One add-on at a time: nobody waits for this, and their services do not start together.
    pub fn ask(&self, addons: &[Manifest]) -> Vec<AddonStatus> {
        addons.iter().filter_map(|addon| self.ask_one(addon)).collect()
    }

    pub(super) fn ask_one(&self, addon: &Manifest) -> Option<AddonStatus> {
        let overview = overview(addon)?;
        let answer = self.call(addon, "native.view", None).ok()?;
        let view: native_ui::View = serde_json::from_value(answer).ok()?;
        native_ui::validate(&view).ok()?;
        AddonStatus::read(&addon.id, &overview.title, view)
    }

    pub(super) fn turn_off(&self, addon: &Manifest, switch: TurnOff) -> Result<(), String> {
        let action = Action { id: switch.id, value: Some(switch.value) };
        self.call(addon, "native.action", Some(action)).map(drop)
    }

    fn call(
        &self,
        addon: &Manifest,
        method: &str,
        action: Option<Action>,
    ) -> Result<serde_json::Value, String> {
        let route = &overview(addon).ok_or("Missing overview")?.route;
        let context = self.context(addon).ok_or("Game context unavailable")?;
        let session = self.host.native_addon_session(&addon.id, Target::GameOverview, route)?;
        let request = serde_json::json!({ "context": context, "action": action });
        self.host.native_addon_call(&session, method, request)
    }

    fn context(&self, addon: &Manifest) -> Option<native_ui::Context> {
        let (game, metadata) = (&self.game, &self.metadata);
        let native = game.platform.as_deref() == Some("native");
        let path =
            |value: &Option<String>| value.clone().filter(|it| !it.is_empty()).map(PathBuf::from);
        let mut executable = path(&metadata.executable).or_else(|| path(&game.executable));
        let declares = |capability| addon.capabilities.contains(&capability);
        let directory = match super::addon::files_target(addon) {
            _ if !declares(Capability::GameFiles) => None,
            Target::GameFrameGeneration if !native => {
                let found = self.host.addon_game_destination(&self.sources, game).ok()?;
                executable = found.executable.map(Into::into).or(executable);
                found.dlss_destination.map(Into::into)
            }
            target => super::addon::resolve_addon_directory(
                target,
                metadata.directory.as_deref().or(game.directory.as_deref()),
                game.platform.as_deref(),
                executable.as_deref(),
            ),
        };
        let launch = if declares(Capability::NativeLaunch) {
            Some(self.host.addon_launch_context(&addon.id, &self.sources, game).ok()?)
        } else {
            None
        };
        Some(native_ui::Context {
            language: self.language.clone(),
            directory,
            native_game: native,
            overview: true,
            game_id: Some(game.id().to_owned()),
            game_name: Some(game.info.name.clone()),
            launcher: Some(game.info.launcher.clone()),
            app_id: game.external_id.clone(),
            prefix: path(&metadata.prefix),
            proton: path(&metadata.proton),
            executable,
            launch,
            ..Default::default()
        })
    }
}

impl Shell {
    pub(super) fn addon_question(&self, game: LibraryGame, metadata: Metadata) -> Question {
        Question {
            host: self.services.clone(),
            sources: self.library_sources.clone(),
            game,
            metadata,
            language: self.preferences.language.clone(),
        }
    }

    pub(super) fn ask_addon_status(
        &mut self,
        question: Question,
        key: String,
        token: Arc<()>,
        cx: &mut Context<Self>,
    ) {
        let addons = self.installed_detail_addons();
        cx.spawn(async move |this, cx| {
            let asked = cx.background_executor().spawn(async move { question.ask(&addons) }).await;
            let _ = this.update(cx, |s, cx| {
                if s.detail_matches(&key, &token) {
                    s.details_runtime.addon_status = asked;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The id and the name of every add-on that is turned on for the game. `kept` tells whether
    /// the launcher keeps its launch settings.
    pub(super) fn active_addons(&self, game: &LibraryGame, kept: bool) -> BTreeMap<String, String> {
        let mut active = BTreeMap::new();
        if let Some(overview) = self.hub.overview.as_ref().filter(|_| kept) {
            let draft = &self.details_runtime.settings.draft;
            active.extend(peligames_desktop::addons::frame_generators(draft, &overview.state));
        }
        if let Some(id) = self.library_runtime.mods.addon_of(game.id()) {
            let addons = self.installed_detail_addons();
            active.extend(addons.into_iter().find(|it| it.id == id).map(|it| (it.id, it.name)));
        }
        let told = self.details_runtime.addon_status.iter().filter(|it| it.active);
        active.extend(told.map(|it| (it.id.clone(), it.title.clone())));
        active
    }
}

#[cfg(test)]
mod tests {
    use super::AddonStatus;
    use peligames_addon_kit::native_ui::{Category, Control, Section, View};

    #[test]
    fn an_addon_tells_whether_it_is_on_and_says_nothing_when_it_is_not_in_the_game() {
        let view = |enabled| View {
            categories: vec![Category {
                id: "overview".into(),
                label: String::new(),
                icon: String::new(),
                hint: String::new(),
                enabled,
                hide_header: false,
                sections: vec![Section {
                    title: String::new(),
                    columns: false,
                    controls: vec![Control::Text { label: "First".into(), text: "1.0".into() }],
                }],
            }],
            ..Default::default()
        };
        let read = |view| AddonStatus::read("first", "1st", view);
        let on = read(view(true)).unwrap();
        assert_eq!((on.title.as_str(), on.text.as_str(), on.active), ("1st", "1.0", true));
        assert!(!read(view(false)).unwrap().active);
        assert!(read(View::default()).is_none());
    }
}
