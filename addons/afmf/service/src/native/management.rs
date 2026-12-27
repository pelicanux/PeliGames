//! The downloaded component: first download, version in use, updates and removal.
use super::{
    button, category, component, errors, game_view, note, paragraph, row, section, Category,
    Context, Control, RpcError, Section, Service, State, Text, Value,
};
use peligames_addon_kit::{native_ui::StatusTone, protocol::TransferProgress};
use peligames_afmf::{
    download::{self, Progress},
    releases::{self, Release},
    runtime,
};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    sync::{atomic::Ordering, Arc},
};

pub(super) const ID: &str = "management";
const DOWNLOAD: &str = "runtime.download.primary";
/// Followed by the version that the page offered.
const UPDATE: &str = "runtime.update.primary.";
const CHECK: &str = "runtime.check";
const SELECT: &str = "runtime.select.";
const REMOVE: &str = "runtime.remove.";
const PROJECT: &str = "https://github.com/serialexperimentslainnnn/afmf-linux";

pub(super) fn page(
    service: &Service,
    t: Text,
    state: &component::State,
    context: &Context,
) -> Category {
    let enabled = !context.running;
    let mut main = Vec::new();
    if !enabled {
        main.push(note(t.get("blocked_running")));
    }
    // With a single version, the card itself offers to remove it.
    let stored = state.versions.len() + state.damaged.len();
    let mut listed = stored > 1;
    if state.ready {
        let checked = service.native.checked.load(Ordering::Relaxed);
        main.push(installed(t, state, checked, !listed, enabled));
    } else if let Some(version) = target_is_damaged(state) {
        // The list below, when there is one, already offers to remove it.
        let actions = (!listed).then(|| remove(t, version, enabled));
        main.push(damaged(t, actions.into_iter().collect()));
    } else {
        main.push(missing(t, enabled));
        listed = stored > 0;
    }
    if context.game_id.is_none() && state.ready {
        main.push(note(t.get("hub_hint")));
    }
    let mut sections = vec![section("", main)];
    if listed {
        sections.push(versions(t, state, enabled));
    }
    sections.push(section(
        "",
        vec![Control::Inline {
            controls: vec![Control::Link {
                label: t.get("project").into(),
                url: PROJECT.into(),
            }],
        }],
    ));
    let mut page = category(
        ID,
        t.get("tab_manage"),
        "download",
        t.get("tab_manage_hint"),
        sections,
    );
    // The card already carries the title and the explanation.
    page.hide_header = true;
    page
}

fn missing(t: Text, enabled: bool) -> Control {
    Control::StatusCard {
        icon: "download".into(),
        tone: StatusTone::Accent,
        title: t.get("missing").into(),
        subtitle: t.get("missing_hint").into(),
        body: Vec::new(),
        actions: vec![button(DOWNLOAD, t.get("download"), enabled)],
    }
}

/// The version to download is already there, incomplete: it has to be removed first.
fn target_is_damaged(state: &component::State) -> Option<&str> {
    let target = state.downloadable();
    state
        .damaged
        .iter()
        .find(|version| *version == target)
        .map(String::as_str)
}

fn damaged(t: Text, actions: Vec<Control>) -> Control {
    Control::StatusCard {
        icon: "runner-warning".into(),
        tone: StatusTone::Danger,
        title: t.get("damaged").into(),
        subtitle: t.get("damaged_hint").into(),
        body: Vec::new(),
        actions,
    }
}

fn installed(
    t: Text,
    state: &component::State,
    checked: bool,
    removable: bool,
    enabled: bool,
) -> Control {
    let update = state.available && state.compatible;
    let badge = match (update, checked && !state.available) {
        (true, _) => "update_available",
        (_, true) => "up_to_date",
        _ => "installed",
    };
    let mut body = vec![Control::StatusStrip {
        badge: t.get(badge).into(),
        detail: t.with("version", "version", &state.current),
        success: badge == "up_to_date",
        actions: vec![Control::LabeledButton {
            id: CHECK.into(),
            label: t.get("check").into(),
            icon: "repair".into(),
            enabled,
            danger: false,
            quiet: true,
            stretch: false,
            confirmation: None,
        }],
    }];
    let stored = state.versions.iter().any(|own| own.version == state.latest);
    if update && state.damaged.contains(&state.latest) {
        body.push(paragraph(t.with(
            "update_damaged",
            "version",
            &state.latest,
        )));
    } else if update && stored {
        // It is put in use from the list below.
    } else if update {
        body.push(row(
            t.with("new_version", "version", &state.latest),
            "",
            button(
                format!("{UPDATE}{}", state.latest),
                t.get("update"),
                enabled,
            ),
        ));
    } else if state.available {
        body.push(paragraph(t.with(
            "update_incompatible",
            "version",
            &state.latest,
        )));
    }
    body.push(row(
        t.get("folder"),
        "",
        Control::FolderButton {
            label: t.get("open").into(),
            path: state.directory.clone().into(),
        },
    ));
    if removable {
        body.push(row(
            t.get("remove_all"),
            t.get("remove_all_hint"),
            remove(t, &state.current, enabled),
        ));
    }
    Control::FormCard {
        heading: Box::new(Control::IconHeading {
            icon: "mango-graphics".into(),
            title: t.get("title").into(),
            subtitle: t.get("tab_manage_hint").into(),
            actions: Vec::new(),
        }),
        badge: state.current.clone(),
        body,
    }
}

fn versions(t: Text, state: &component::State, enabled: bool) -> Section {
    let item = |version: &str, subtitle: &str, current: bool, actions| Control::Item {
        badge: None,
        leading: Vec::new(),
        title: version.into(),
        subtitle: subtitle.into(),
        accent: current.then_some(true),
        actions,
        reorder: None,
    };
    let usable = state.versions.iter().map(|own| {
        let current = own.current;
        let mut actions = Vec::new();
        if !current && own.compatible {
            let id = format!("{SELECT}{}", own.version);
            actions.push(button(id, t.get("use"), enabled));
        }
        actions.push(remove(t, &own.version, enabled));
        let subtitle = if current { t.get("in_use") } else { "" };
        item(&own.version, subtitle, current, actions)
    });
    let damaged = state.damaged.iter().map(|version| {
        let actions = vec![remove(t, version, enabled)];
        item(version, t.get("damaged_version"), false, actions)
    });
    section(t.get("versions"), usable.chain(damaged).collect())
}

fn remove(t: Text, version: &str, enabled: bool) -> Control {
    Control::Button {
        id: format!("{REMOVE}{version}"),
        label: t.get("remove").into(),
        enabled,
        danger: true,
        confirmation: Some(t.get("remove_confirm").into()),
    }
}

enum Task {
    Check,
    FirstDownload,
    Update(Release),
}

pub(super) fn action(
    service: &Service,
    root: PathBuf,
    context: &Context,
    t: Text,
    id: &str,
) -> Result<Value, RpcError> {
    let busy = |e: RpcError| errors::explain(t, "error_busy", &e.message);
    service.jobs.idle().map_err(busy)?;
    let files = |e: String| errors::explain(t, "error_files", &e);
    if let Some(version) = id.strip_prefix(SELECT) {
        component::select(&root, version).map_err(files)?;
        return Ok(Value::Null);
    }
    if let Some(version) = id.strip_prefix(REMOVE) {
        component::remove(&root, version).map_err(files)?;
        return Ok(Value::Null);
    }
    let state = component::state(&root).map_err(files)?;
    let task = if let Some(version) = id.strip_prefix(UPDATE) {
        // The version in use is never replaced by an older one.
        if releases::version(version) <= releases::version(&state.current) {
            return Ok(Value::Null);
        }
        // The release is settled here: a newer catalog does not change what was accepted.
        Task::Update(download::release(&root, Some(version)).map_err(files)?)
    } else {
        match id {
            CHECK => Task::Check,
            // An old page may still offer it; there is nothing left to prepare.
            DOWNLOAD if state.ready => return Ok(Value::Null),
            DOWNLOAD => Task::FirstDownload,
            _ => return Err(super::error("Unknown AFMF operation")),
        }
    };
    let (screens, context) = (service.native.clone(), context.clone());
    let job = service
        .jobs
        .start(&service.runtime, move |progress| async move {
            let progress = translated(t, progress);
            match task {
                Task::Check => refresh(&screens, &root, true, &progress)
                    .await
                    .map_err(|e| errors::text(t, "error_check", &e))?,
                Task::FirstDownload => {
                    // Without an answer, the version known to work is downloaded.
                    let _ = refresh(&screens, &root, false, &progress).await;
                    let release = component::state(&root)
                        .and_then(|state| download::release(&root, Some(state.downloadable())))
                        .map_err(|e| errors::text(t, "error_files", &e))?;
                    prepare(root, t, release, &progress).await?;
                    screens.next_view(&context, |next| next.category = Some(game_view::ID));
                }
                Task::Update(release) => prepare(root, t, release, &progress).await?,
            }
            Ok(Value::Null)
        })
        .map_err(busy)?;
    Ok(json!({"job": job}))
}

/// Asks for the newest release; without `force`, a recent answer is enough.
async fn refresh(
    screens: &State,
    root: &Path,
    force: bool,
    progress: &Progress,
) -> Result<(), String> {
    progress(TransferProgress {
        phase: "checking",
        ..Default::default()
    });
    releases::check(root, force).await?;
    screens.checked.store(true, Ordering::Relaxed);
    Ok(())
}

/// Puts the release in use, downloading it only when it is not stored yet.
async fn prepare(
    root: PathBuf,
    t: Text,
    release: Release,
    progress: &Progress,
) -> Result<(), String> {
    let files = |e: String| errors::text(t, "error_files", &e);
    let stored = runtime::location(&root, &release.version).map_err(files)?;
    if runtime::validate(&stored).is_ok() {
        component::select(&root, &release.version).map_err(files)?;
        return Ok(());
    }
    let bytes = download::fetch(&release, progress)
        .await
        .map_err(|e| errors::text(t, "error_download", &e))?;
    download::store(root, release, bytes, progress)
        .await
        .map_err(files)
}

/// The launcher shows the phase as it comes.
fn translated(t: Text, progress: Progress) -> Progress {
    Arc::new(move |step| {
        let phase = match step.phase {
            "checking" => "phase_checking",
            "connecting" => "phase_connecting",
            "downloading" => "phase_downloading",
            "verifying" => "phase_verifying",
            _ => "phase_extracting",
        };
        progress(TransferProgress {
            phase: t.get(phase),
            ..step
        })
    })
}
