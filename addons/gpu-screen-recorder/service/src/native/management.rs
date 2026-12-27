//! Tab "Manage": only the recorder itself.
use super::{available, game::Game, link, note, refusal::refuse, row, Screen, Text, PROJECT};
use crate::service::{error, Service};
use peligames_addon_kit::{
    native_ui::{Category, Control, StatusTone},
    protocol::RpcError,
};
use peligames_gpu_screen_recorder::capture_runtime::{self, RuntimeStatus};
use serde_json::Value;

const ID: &str = "management";
const ICON: &str = "settings";
const PORTABLE: &str = "https://github.com/pkgforge-dev/gpu-screen-recorder-AppImage";

/// Which recorder a capture would use.
pub(super) enum Recorder {
    Missing,
    /// Installed by the system, without the controls that PeliGames needs.
    Outdated,
    System(Option<String>),
    Managed(RuntimeStatus),
}

impl Recorder {
    pub(super) fn find(service: &Service) -> Self {
        let managed = service
            .native
            .runtime()
            .filter(|runtime| runtime.installed)
            .map(Self::Managed);
        match service.native.support() {
            Some(Ok(support)) if !support.installed => Self::Missing,
            Some(Ok(support)) if !support.ipc => Self::Outdated,
            Some(Ok(support)) => managed.unwrap_or(Self::System(support.executable)),
            // It exists but did not answer: the attempt to record gives the real reason.
            Some(Err(_)) | None => managed.unwrap_or(Self::System(None)),
        }
    }

    pub(super) fn ready(&self) -> bool {
        matches!(self, Self::System(_) | Self::Managed(_))
    }
}

pub(super) fn category(screen: &Screen) -> Category {
    let t = screen.t;
    let running = screen.service.jobs.idle().is_err();
    let free = !screen.capturing() && !running;
    let mut controls = Vec::new();
    if screen.capturing() {
        controls.push(note(t, "manage_locked"));
    } else if running {
        controls.push(note(t, "operation_running"));
    }
    match &screen.recorder {
        Recorder::Missing => controls.push(download_card(t, "recorder_missing", free)),
        Recorder::Outdated => controls.push(download_card(t, "recorder_outdated", free)),
        Recorder::System(path) => {
            let path = path.clone().unwrap_or_default();
            controls.push(recorder_card(
                status(t.get("recorder_system"), path),
                vec![row(
                    t.get("use_managed"),
                    t.get("use_managed_hint"),
                    vec![download(t, "runtime.download", "download", free)],
                )],
            ));
        }
        Recorder::Managed(runtime) => controls.push(managed(t, runtime, free)),
    }
    if screen.recorder.ready() {
        if screen.game.is_none() {
            controls.push(note(t, "open_a_game"));
        }
        controls.push(Control::Inline {
            controls: vec![
                link(t, "project_link", PROJECT),
                link(t, "portable_link", PORTABLE),
            ],
        });
    }
    super::category(t, ID, ICON, "", controls)
}

fn download_card(t: &Text, key: &str, enabled: bool) -> Control {
    Control::StatusCard {
        icon: "download".into(),
        tone: StatusTone::Accent,
        title: t.get(key),
        subtitle: t.get(&format!("{key}_hint")),
        body: Vec::new(),
        actions: vec![download(
            t,
            "runtime.download.primary",
            "recorder_download",
            enabled,
        )],
    }
}

fn download(t: &Text, id: &str, key: &str, enabled: bool) -> Control {
    Control::LabeledButton {
        id: id.into(),
        label: t.get(key),
        icon: "download".into(),
        enabled,
        danger: false,
        quiet: false,
        stretch: false,
        confirmation: None,
    }
}

fn status(badge: String, detail: String) -> Control {
    Control::StatusStrip {
        badge,
        detail,
        success: true,
        actions: Vec::new(),
    }
}

fn recorder_card(status: Control, rows: Vec<Control>) -> Control {
    Control::FormCard {
        heading: Box::new(Control::IconHeading {
            icon: "matrix-screen".into(),
            title: super::TITLE.into(),
            subtitle: String::new(),
            actions: Vec::new(),
        }),
        badge: String::new(),
        body: std::iter::once(status).chain(rows).collect(),
    }
}

fn managed(t: &Text, runtime: &RuntimeStatus, enabled: bool) -> Control {
    let detail = format!(
        "{} · {} · {}",
        runtime.version,
        t.size(runtime.bytes),
        t.get("portable_package")
    );
    let mut rows = vec![row(
        t.get("repair"),
        String::new(),
        vec![download(t, "runtime.download", "repair_action", enabled)],
    )];
    let folder = std::path::PathBuf::from(&runtime.directory);
    if folder.is_dir() {
        rows.push(row(
            t.get("recorder_folder"),
            String::new(),
            vec![Control::FolderButton {
                label: t.get("open"),
                path: folder,
            }],
        ));
    }
    rows.push(row(
        t.get("remove"),
        t.get("remove_hint"),
        vec![Control::Button {
            id: "runtime.remove".into(),
            label: t.get("remove_action"),
            enabled,
            danger: true,
            confirmation: Some(t.get("remove_confirm")),
        }],
    ));
    recorder_card(status(t.get("recorder_installed"), detail), rows)
}

pub(super) fn action(
    service: &Service,
    t: &Text,
    game: Option<&Game>,
    id: &str,
) -> Result<Value, RpcError> {
    if !service.idle() || service.native.start.pending().is_some() {
        return Err(error(t.get("manage_locked")));
    }
    available(service, t)?;
    match id {
        "runtime.download" | "runtime.download.primary" => {
            // Only the first download continues to the capture tab; a repair stays here.
            let next = game
                .filter(|_| !Recorder::find(service).ready())
                .map(|game| game.key.clone());
            let state = service.native.clone();
            let (failed, owner) = (t.get("download_failed"), game.map(|game| game.key.clone()));
            service.download_runtime(move |outcome| {
                state.recorder_changed();
                match outcome {
                    Ok(value) => {
                        state.announce_download(next);
                        Ok(value)
                    }
                    Err(detail) => {
                        state.refusal.note(owner, ID, detail);
                        Err(failed)
                    }
                }
            })
        }
        "runtime.remove" => {
            let removed = capture_runtime::remove(|| !service.idle());
            service.native.recorder_changed();
            removed
                .map(|_| Value::Null)
                .map_err(|detail| refuse(service, t, game, ID, "remove_failed", detail))
        }
        _ => Err(error("Unknown recorder action")),
    }
}
