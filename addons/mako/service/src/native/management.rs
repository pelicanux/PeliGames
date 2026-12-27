//! "Gerenciar": the downloaded component, shared by every game. No setting of a game lives here.
use super::{
    button, category, game::Game, game_view, job, project_link, removal, row, section, text,
    Outcome, Text,
};
use crate::Service;
use peligames_addon_kit::{
    native_ui::{Category, Control, StatusTone},
    protocol::TransferProgress,
};
use peligames_mako::{
    self as mako, management,
    versions::{self, Installed, Known},
};
use serde_json::Value;
use std::{path::Path, sync::Arc};

pub(super) const TAB: &str = "management";
const DOWNLOAD: &str = "runtime.download.primary";
const UPDATE: &str = "runtime.update.primary";
const CHECK: &str = "runtime.check";
const REMOVE: &str = "runtime.remove";
const REMOVE_VERSION: &str = "runtime.version.remove:";
const COMPONENT: &str = "mako";

pub(super) fn tab(t: Text, root: &Path) -> Result<Category, String> {
    let versions = versions::installed(root, COMPONENT)?;
    let mut tab = category(TAB, t.get("manage"), "download", t.get("manage.hint"));
    let component = match versions.iter().find(|version| version.current) {
        Some(current) => {
            let known = versions::known(root, COMPONENT)?;
            downloaded(
                t,
                current,
                &known,
                versions.iter().any(|version| version.in_use),
            )
        }
        None => missing(t, management::supported_platform()),
    };
    tab.sections.push(section("", vec![component]));
    let kept: Vec<_> = versions
        .iter()
        .filter(|version| !version.current)
        .map(|version| kept_version(t, version))
        .collect();
    if !kept.is_empty() {
        tab.sections.push(section(t.get("versions"), kept));
    }
    tab.sections.push(section("", vec![project_link(t)]));
    Ok(tab)
}

fn missing(t: Text, supported: bool) -> Control {
    let (tone, title, subtitle, actions) = if supported {
        (
            StatusTone::Accent,
            "missing",
            t.get("missing.hint"),
            vec![button(DOWNLOAD, t.get("download"))],
        )
    } else {
        (StatusTone::Danger, "missing.platform", "", Vec::new())
    };
    Control::StatusCard {
        icon: "download".into(),
        tone,
        title: t.get(title).into(),
        subtitle: subtitle.into(),
        body: Vec::new(),
        actions,
    }
}

fn downloaded(t: Text, current: &Installed, known: &Known, in_use: bool) -> Control {
    let badge = if known.newer {
        "badge.update"
    } else if known.recent {
        "badge.updated"
    } else {
        "badge.installed"
    };
    let mut body = vec![Control::StatusStrip {
        badge: t.get(badge).into(),
        detail: t.with("version.number", "version", &current.version),
        success: !known.newer,
        actions: vec![button(CHECK, t.get("check"))],
    }];
    if known.newer && known.compatible {
        body.push(row(
            t.with("update.available", "version", &known.version),
            "",
            button(UPDATE, t.get("update")),
        ));
    } else if known.newer {
        body.push(text(t.with(
            "update.incompatible",
            "version",
            &known.version,
        )));
    }
    body.push(row(
        t.get("folder"),
        "",
        Control::FolderButton {
            label: t.get("open").into(),
            path: current.directory.clone().into(),
        },
    ));
    body.push(if in_use {
        text(t.get("remove.in_use"))
    } else {
        row(
            t.get("remove.title"),
            t.get("remove.hint"),
            removal(REMOVE, t.get("remove"), t.get("remove.confirm")),
        )
    });
    Control::FormCard {
        heading: Box::new(Control::SettingsHeading {
            title: "MAKO Renderer".into(),
            hint: String::new(),
            badge: String::new(),
            accent: false,
        }),
        badge: String::new(),
        body,
    }
}

fn kept_version(t: Text, version: &Installed) -> Control {
    Control::Row {
        label: version.version.clone(),
        text: if version.in_use {
            t.get("version.in_use").into()
        } else {
            String::new()
        },
        controls: if version.in_use {
            Vec::new()
        } else {
            vec![removal(
                format!("{REMOVE_VERSION}{}", version.version),
                t.get("remove"),
                t.get("version.remove"),
            )]
        },
    }
}

pub(super) fn action(
    service: &Service,
    root: &Path,
    t: Text,
    game: Option<&Game>,
    id: &str,
) -> Outcome {
    let root = root.to_owned();
    match id {
        CHECK => job(service, t, move |_| async move {
            versions::check_updates(&root, COMPONENT).await?;
            Ok(Value::Null)
        }),
        DOWNLOAD | UPDATE => {
            // A newer version that needs a newer launcher must not stop the first download.
            let known = versions::known(&root, COMPONENT)?;
            let version = if known.compatible {
                known.version
            } else {
                mako::release(COMPONENT)?.0.into()
            };
            let back = game.filter(|_| id == DOWNLOAD).map(|game| game.key.clone());
            let drafts = service.drafts.clone();
            job(service, t, move |report| async move {
                let progress = Arc::new(move |step: management::InstallProgress| {
                    report(TransferProgress {
                        phase: t.phase(step.phase),
                        downloaded: step.downloaded,
                        total: step.total,
                    })
                });
                management::install(root, COMPONENT.into(), Some(version), progress).await?;
                if let Some(game) = back {
                    drafts.jump(&game, game_view::TAB);
                }
                Ok(Value::Null)
            })
        }
        REMOVE => versions::uninstall(&root, COMPONENT.into()).map(|()| Value::Null),
        _ => {
            let version = id
                .strip_prefix(REMOVE_VERSION)
                .ok_or_else(|| format!("Unknown MAKO control: {id}"))?;
            versions::remove_backup(&root, COMPONENT.into(), version.into()).map(|()| Value::Null)
        }
    }
}
