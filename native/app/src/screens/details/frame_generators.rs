//! Only one frame generator runs in a game. What the launcher keeps about the others is turned off
//! here, and the ones that live in the files of the game are asked to turn themselves off, through
//! the switch of their overview.
use super::{addon_status::Question, *};
use peligames_addon_kit::manifest::{Capability, Manifest};
use peligames_desktop::addons::exclusive;

/// What happened with the other generators of the game, by name.
#[derive(Debug, Default, PartialEq, Eq)]
struct Others {
    turned_off: Vec<String>,
    /// Still on, with the reason when there is one.
    left: Vec<(String, Option<String>)>,
}

/// The launcher keeps the choice of who takes part in opening the game.
fn kept(addon: &Manifest) -> bool {
    addon.capabilities.contains(&Capability::NativeLaunch)
}

fn generator(addon: &Manifest) -> bool {
    exclusive(addon.category.as_ref())
}

impl Question {
    fn turned_on(&self, addon: &Manifest) -> bool {
        if kept(addon) {
            let launch = self.host.addon_launch_context(&addon.id, &self.sources, &self.game);
            return launch.is_ok_and(|launch| launch.selection.is_some_and(|own| own.enabled));
        }
        self.ask_one(addon).is_some_and(|status| status.active)
    }

    /// Leaves `chosen` as the only generator of the game, if it is on.
    fn leave_only(&self, chosen: &Manifest, addons: &[Manifest]) -> Others {
        let mut others = Others::default();
        if !self.turned_on(chosen) {
            return others;
        }
        match self.host.turn_off_competing_launch(&chosen.id, &self.sources, &self.game) {
            Ok(names) => others.turned_off = names,
            Err((names, error)) => {
                others.left.extend(names.into_iter().map(|name| (name, Some(error.clone()))));
            }
        }
        for other in addons.iter().filter(|other| generator(other) && !kept(other)) {
            if other.id == chosen.id {
                continue;
            }
            let Some(status) = self.ask_one(other).filter(|status| status.active) else { continue };
            let refused = status.turn_off.and_then(|switch| self.turn_off(other, switch).err());
            if self.turned_on(other) {
                others.left.push((other.name.clone(), refused));
            } else {
                others.turned_off.push(other.name.clone());
            }
        }
        others
    }
}

impl Shell {
    /// An add-on changed something in the open game.
    pub(super) fn settle_frame_generators(&mut self, changed: &str, cx: &mut Context<Self>) {
        let addons = self.installed_detail_addons();
        let chosen = addons.iter().find(|addon| addon.id == changed && generator(addon)).cloned();
        let game = self.details_runtime.selected.clone();
        let metadata = self.details_runtime.metadata.clone();
        let (Some(chosen), Some(game), Some(metadata)) = (chosen, game, metadata) else {
            return self.read_details_again(cx);
        };
        let question = self.addon_question(game, metadata);
        let token = self.details_runtime.request.clone();
        cx.spawn(async move |this, cx| {
            let settling = async move { question.leave_only(&chosen, &addons) };
            let others = cx.background_executor().spawn(settling).await;
            let _ = this.update(cx, |s, cx| {
                s.tell_other_generators(others, cx);
                if Arc::ptr_eq(&token, &s.details_runtime.request) {
                    s.read_details_again(cx);
                }
            });
        })
        .detach();
    }

    fn tell_other_generators(&mut self, others: Others, cx: &mut Context<Self>) {
        let say = |key, name: &str| self.i18n.section("native-chrome", key).replace("{name}", name);
        let mut notices = Vec::new();
        if !others.turned_off.is_empty() {
            notices.push(("info", say("generator_turned_off", &others.turned_off.join(", "))));
        }
        for (name, reason) in others.left {
            let told = say("generator_left", &name);
            notices
                .push(("error", reason.map_or(told.clone(), |reason| format!("{told} {reason}"))));
        }
        for (kind, message) in notices {
            self.push_notice(kind, None, message, None, cx);
        }
    }

    fn read_details_again(&mut self, cx: &mut Context<Self>) {
        self.details_runtime.settings.loaded_key = None;
        if let Some(game) = self.details_runtime.selected.clone() {
            self.load_game_details(&game, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Others, Question};
    use peligames_addon_kit::{
        fixture,
        manifest::{Capability, Category, Contribution, Manifest, Target},
        package,
    };
    use peligames_desktop::{
        DesktopServices, GameInfo, addons::Operation, library::LibraryGame, library::Sources,
    };
    use serde_json::json;
    use std::{fs, path::Path, sync::Arc};

    /// A generator in the files of the game: here it is on while the file `ON` exists.
    const SERVICE: &str = r#"#!/bin/sh
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed 's/.*"id":\([0-9][0-9]*\).*/\1/')
  case "$line" in
    *'"method":"initialize"'*) result='{"host_api":1,"addon_id":"ADDON","addon_version":"0.1.0"}';;
    *'"method":"native.action"'*'"id":"power"'*) rm -f 'ON'; result=null;;
    *'"method":"native.view"'*) on=false; [ -f 'ON' ] && on=true
      result='{"title":"T","categories":[{"id":"overview","label":"T","icon":"settings","hint":"","enabled":'$on',"sections":[{"title":"","controls":[{"kind":"text","label":"T","text":"1"}SWITCH]}]}]}';;
    *) result=null;;
  esac
  printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$id" "$result"
done
"#;
    const SWITCH: &str = r#",{"kind":"switch","id":"power","label":"","hint":"","enabled":true,"checked":true,"on":"on","off":"off"}"#;

    fn install(
        host: &DesktopServices,
        root: &Path,
        id: &str,
        launches: bool,
        switch: &str,
    ) -> Manifest {
        let mut manifest = fixture::manifest(id);
        manifest.category = Some(Category::FrameGeneration);
        manifest.capabilities = if launches { vec![Capability::NativeLaunch] } else { vec![] };
        manifest.entrypoints.ui = Some("ui/index.native.json".into());
        manifest.contributions =
            [(Target::GameFrameGeneration, "game"), (Target::GameOverview, "overview")]
                .map(|(target, route)| Contribution {
                    target,
                    route: route.into(),
                    title: id.into(),
                    descriptions: Default::default(),
                    reset_category: None,
                })
                .into();
        let on = root.join(format!("{id}-on"));
        let service = SERVICE.replace("ADDON", id).replace("SWITCH", switch);
        let bytes = fixture::pack(manifest.clone(), &service.replace("ON", on.to_str().unwrap()));
        let file = root.join(format!("{id}.pg"));
        fs::write(&file, &bytes).unwrap();
        for operation in
            [Operation::Import(file, package::digest(&bytes)), Operation::Enable(id.into(), true)]
        {
            host.addon_operation(operation, Arc::new(|_| {})).unwrap();
        }
        manifest
    }

    #[test]
    fn the_generator_that_is_turned_on_is_the_only_one() {
        let root =
            std::env::temp_dir().join(format!("peligames-generators-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("game")).unwrap();
        let host = DesktopServices::open(root.join("config")).unwrap();
        let addons = [
            install(&host, &root, "launches", true, ""),
            install(&host, &root, "files", false, SWITCH),
            install(&host, &root, "stubborn", false, ""),
        ];
        let mut game = LibraryGame::from_info(GameInfo {
            name: "Fixture".into(),
            path: root.join("game").to_string_lossy().into_owned(),
            launcher: "Faugus".into(),
            app_id: Some("fixture".into()),
            cover_url: None,
        });
        game.external_id = Some("Faugus:native:fixture".into());
        let sources = Sources { home: root.join("home"), peligames_config: root.join("config") };
        let metadata = host.game_metadata(&sources, &game).unwrap();
        let question =
            Question { host: host.clone(), sources, game, metadata, language: "pt-BR".into() };
        let [launches, files, stubborn] = &addons;
        let choose = |enabled: bool| {
            let choice = json!({"enabled": enabled, "data": {"multiplier": 2}});
            let Question { sources, game, .. } = &question;
            host.select_addon_launch("launches", sources, game, &choice).unwrap();
        };
        let turn_on = |id: &str| fs::write(root.join(format!("{id}-on")), "").unwrap();
        let names =
            |names: &[&Manifest]| names.iter().map(|one| one.name.clone()).collect::<Vec<_>>();

        // From the files of the game, over the one that the launcher keeps.
        choose(true);
        assert_eq!(question.leave_only(files, &addons), Others::default(), "it is not on");
        turn_on("files");
        let others = question.leave_only(files, &addons);
        assert_eq!((others.turned_off, others.left), (names(&[launches]), vec![]));
        assert!(!question.turned_on(launches) && question.turned_on(files));

        // And the other way around.
        choose(true);
        turn_on("stubborn");
        let others = question.leave_only(launches, &addons);
        assert_eq!(others.turned_off, names(&[files]));
        assert_eq!(others.left, [(stubborn.name.clone(), None)], "it offers no way");
        assert!(question.turned_on(launches) && !question.turned_on(files));
        drop(question);
        let _ = fs::remove_dir_all(root);
    }
}
