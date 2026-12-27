use super::*;
use crate::fixture::Profile;
use peligames_addon_kit::native_ui::Context;
use peligames_gpu_screen_recorder::{
    capture::{saved_settings, CaptureSupport},
    capture_runtime::RuntimeStatus,
    failure::{Failure, FailureKind},
};
use serde_json::json;

pub(super) struct Fixture {
    pub(super) service: Service,
    pub(super) profile: Profile,
    pub(super) context: Context,
}

impl Fixture {
    pub(super) fn new() -> Self {
        let profile = Profile::new();
        let service = Service::new();
        let directory = profile.root.join("game");
        std::fs::create_dir_all(&directory).unwrap();
        let context = Context {
            language: "pt-BR".into(),
            directory: Some(directory),
            game_id: Some("/games/Hades".into()),
            game_name: Some("Hades".into()),
            launcher: Some("Steam".into()),
            app_id: Some("Steam:native::1145360".into()),
            ..Default::default()
        };
        // The first call also points the core at the disposable profile.
        profile
            .call(&service, "session.status", Value::Null)
            .unwrap();
        let fixture = Self {
            service,
            profile,
            context,
        };
        fixture.recorder(true, true);
        fixture
    }

    pub(super) fn recorder(&self, installed: bool, ipc: bool) {
        let native = &self.service.native;
        native.support.answer(Ok(CaptureSupport {
            installed,
            ipc,
            portal: true,
            monitors: vec!["DP-1".into()],
            executable: installed.then(|| "/usr/bin/gpu-screen-recorder".into()),
        }));
        native.runtime.answer(Ok(RuntimeStatus {
            installed: installed && ipc,
            version: "6.1.4",
            source: "",
            bytes: 43_000_000,
            directory: self.profile.root.to_string_lossy().into_owned(),
        }));
    }

    pub(super) fn game(&self) -> Game {
        Game::from_context(&self.context).unwrap()
    }

    pub(super) fn view(&self) -> View {
        let request = json!({"context": self.context, "action": null});
        let view = self
            .profile
            .call(&self.service, "native.view", request)
            .unwrap();
        serde_json::from_value(view).unwrap()
    }

    pub(super) fn act(&self, id: &str, value: Option<&str>) -> Result<Value, RpcError> {
        let request = json!({"context": self.context, "action": {"id": id, "value": value}});
        self.profile.call(&self.service, "native.action", request)
    }

    /// The capture tab as drawn for a state that needs a real recorder.
    fn capture(&self, status: CaptureStatus) -> String {
        let (t, game) = (Text::new("pt-BR"), self.game());
        let mut screen = Screen::new(&self.service, &t, Some(&game));
        screen.status = status;
        let view = View {
            title: TITLE.into(),
            categories: vec![
                capture::category(&screen, &game),
                management::category(&screen),
            ],
            ..Default::default()
        };
        ui::validate(&view).unwrap();
        serde_json::to_string(&view.categories[0]).unwrap()
    }
}

fn ids(view: &View) -> Vec<&str> {
    view.categories.iter().map(|c| c.id.as_str()).collect()
}

fn find<'a>(view: &'a View, id: &str) -> &'a Category {
    view.categories.iter().find(|c| c.id == id).unwrap()
}

pub(super) fn json(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap()
}

#[test]
fn a_missing_recorder_opens_the_only_required_step_and_continues_to_the_capture_tab() {
    let mut fixture = Fixture::new();
    for (ipc, title) in [(false, "Falta baixar o gravador"), (true, "é antigo")] {
        // An installed recorder without remote controls is the outdated one.
        fixture.recorder(ipc, false);
        let view = fixture.view();
        assert_eq!(ids(&view)[..2], ["management", "capture"]);
        assert!(!find(&view, "capture").enabled);
        let management = json(find(&view, "management"));
        assert!(management.contains(title) && management.contains("runtime.download.primary"));
        assert!(view.select_category.is_none());
    }
    fixture
        .service
        .native
        .announce_download(Some(fixture.game().key));
    fixture.recorder(true, true);
    let view = fixture.view();
    assert_eq!(ids(&view)[0], "capture");
    assert_eq!(view.select_category.as_deref(), Some("capture"));
    assert!(fixture.view().select_category.is_none());

    fixture.context.game_id = None;
    fixture.context.app_id = None;
    let view = fixture.view();
    assert_eq!(ids(&view)[0], "management");
    assert!(!ids(&view).contains(&"capture"));
    assert!(json(find(&view, "management")).contains("abra um jogo"));
    assert!(fixture.act("capture.record.primary", None).is_err());
}

#[test]
fn opening_the_tab_prepares_the_game_without_losing_saved_choices() {
    let fixture = Fixture::new();
    let key = fixture.game().key;
    fixture.view();
    let created = saved_settings(&key).unwrap().unwrap();
    assert_eq!(created.replay_seconds, 30);
    assert_eq!(created.steam_app_id, "1145360");
    assert!(created.game_directory.ends_with("/game"));
    let mut custom = created;
    custom.replay_on_launch = true;
    custom.replay_seconds = 137;
    custom.method = "direct".into();
    custom.monitor = "DP-1".into();
    custom.game_directory = "/moved".into();
    fixture.service.prepare(&custom).unwrap();
    let view = json(&fixture.view());
    assert!(view.contains("últimos 2 min 17 s"));
    fixture.act("capture.quality", Some("high")).unwrap();
    let saved = saved_settings(&key).unwrap().unwrap();
    assert!(saved.replay_on_launch);
    assert_eq!(
        (saved.method.as_str(), saved.monitor.as_str()),
        ("direct", "DP-1")
    );
    assert_eq!(saved.replay_seconds, 137);
    assert!(saved.game_directory.ends_with("/game"));
    assert_eq!(saved.selection.resolution, "1920x1080");
}

#[test]
fn simple_choices_save_at_once_and_reveal_only_what_matters() {
    let fixture = Fixture::new();
    let saved = || {
        saved_settings(&fixture.game().key)
            .unwrap()
            .unwrap()
            .selection
    };
    let capture = || json(find(&fixture.view(), "capture"));
    let start = capture();
    assert!(start.contains("capture.record.primary") && start.contains("capture.replay.start"));
    assert!(!start.contains("capture.noise") && !start.contains("Personalizada"));
    fixture.act("capture.microphone", Some("true")).unwrap();
    assert!(capture().contains("capture.noise"));
    fixture.act("capture.noise", Some("true")).unwrap();
    assert!(saved().microphone && saved().microphone_noise_reduction);
    fixture.act("capture.sound", Some("computer")).unwrap();
    assert_eq!(saved().output_source, "default_output");
    fixture.act("capture.sound", Some("none")).unwrap();
    assert!(!saved().desktop_audio);
    fixture
        .game()
        .change(&fixture.service, |options| options.selection.fps = 144)
        .unwrap();
    assert!(capture().contains("Personalizada"));
}

#[test]
fn each_capture_state_shows_one_explanation_and_only_its_own_buttons() {
    let fixture = Fixture::new();
    let key = fixture.game().key;
    let status = |phase: &str, recording, replay| CaptureStatus {
        phase: phase.into(),
        game_key: Some(key.clone()),
        game_name: Some("Hades".into()),
        recording,
        replay,
        ..Default::default()
    };
    let shows = |status: CaptureStatus, present: &[&str]| {
        let capture = fixture.capture(status);
        for id in [
            "capture.record.primary",
            "capture.cancel",
            "capture.stop.primary",
            "capture.replay.save.primary",
            "capture.replay.stop",
            "capture.long.start",
            "capture.long.stop",
            "capture.other.stop",
            "capture.quality",
        ] {
            assert_eq!(
                capture.contains(&format!("\"{id}\"")),
                present.contains(&id),
                "{id}: {capture}"
            );
        }
        capture
    };
    shows(
        status("idle", false, false),
        &["capture.record.primary", "capture.quality"],
    );
    shows(status("starting", false, true), &["capture.cancel"]);
    let recording = shows(status("active", true, false), &["capture.stop.primary"]);
    assert!(recording.contains("Os ajustes voltam quando você parar."));
    let replay = ["capture.replay.save.primary", "capture.replay.stop"];
    shows(
        status("active", false, true),
        &[&replay[..], &["capture.long.start"]].concat(),
    );
    shows(
        status("active", true, true),
        &[&replay[..], &["capture.long.stop"]].concat(),
    );
    let other = CaptureStatus {
        game_key: Some("other".into()),
        game_name: Some("Celeste".into()),
        ..status("active", true, false)
    };
    let other = shows(other, &["capture.other.stop"]);
    assert!(other.contains("Gravando outro jogo: Celeste"));
}

#[test]
fn failures_offer_the_way_out_and_leave_when_a_choice_changes() {
    let mut fixture = Fixture::new();
    let options = fixture.game().options();
    let start = fixture.service.native.start.clone();
    for language in ["pt-BR", "en"] {
        fixture.context.language = language.into();
        for (kind, fix) in [
            (FailureKind::GameAudio, "capture.fix.sound.primary"),
            (FailureKind::Portal, ""),
            (FailureKind::Codec, "capture.fix.codec.primary"),
            (FailureKind::Encoder, ""),
            (FailureKind::NoiseReduction, "capture.fix.noise.primary"),
            (FailureKind::Timeout, ""),
            (FailureKind::Busy, ""),
            (FailureKind::Other, ""),
        ] {
            start.fixture(&options, Some(Failure::new(kind, "frase do núcleo")));
            let view = json(find(&fixture.view(), "capture"));
            assert!(
                view.contains("\"capture.retry\"") && view.contains(fix),
                "{kind:?}"
            );
            // The sentence of the core is only a technical detail.
            assert_eq!(view.contains("frase do núcleo"), kind == FailureKind::Other);
            fixture.act("capture.quality", Some("light")).unwrap();
            assert!(!json(&fixture.view()).contains("capture.retry"));
        }
        start.fixture(&options, Some(Failure::new(FailureKind::Canceled, "")));
        assert!(json(&fixture.view()).contains("capture.record.primary"));
    }
}

#[test]
fn a_start_in_progress_blocks_changes_until_it_ends() {
    let mut fixture = Fixture::new();
    let options = fixture.game().options();
    fixture.service.native.start.fixture(&options, None);
    let view = fixture.view();
    assert_eq!(view.refresh_ms, Some(BUSY_REFRESH_MS));
    assert!(json(&view).contains("Preparando a gravação"));
    for id in [
        "capture.quality",
        "capture.record.primary",
        "runtime.remove",
        "runtime.download",
    ] {
        assert!(fixture.act(id, Some("light")).is_err(), "{id}");
    }
    fixture.context.app_id = Some("Steam:native::504230".into());
    let other = json(&fixture.view());
    assert!(other.contains("Gravando outro jogo: Hades") && !other.contains("capture.other.stop"));
}

#[test]
fn every_catalog_sentence_is_used() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut source = std::fs::read_to_string(folder.join("native.rs")).unwrap();
    for entry in std::fs::read_dir(folder.join("native")).unwrap().flatten() {
        if entry.file_name() != "tests.rs" {
            source += &std::fs::read_to_string(entry.path()).unwrap();
        }
    }
    let texts: std::collections::BTreeMap<String, String> =
        serde_json::from_str(include_str!("../../../ui/locales/en.json")).unwrap();
    let unused: Vec<_> = texts
        .keys()
        .filter(|key| {
            // Keys built from a prefix: the name of a tab, a choice, or the hint of a card.
            let base = key.strip_suffix("_hint").unwrap_or(key);
            let built = ["tab_", "quality_", "sound_"]
                .iter()
                .find_map(|prefix| base.strip_prefix(prefix));
            ![key.as_str(), base]
                .into_iter()
                .chain(built)
                .any(|key| source.contains(&format!("\"{key}\"")))
        })
        .collect();
    assert!(unused.is_empty(), "{unused:?}");
}
