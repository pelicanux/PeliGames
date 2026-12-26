//! Per-game download queue:
//! browser/NXM capture, MD5 folder watch, progress tracking, requirements inspection,
//! and one-click install and inspect actions.
mod actions;
use super::{
    catalog::{browse::effective_domain, detail::requirements_section},
    safe_id, UiText,
};
use crate::commands::{
    api::{self, GameView},
    nexus_downloads::Download,
};
pub(super) use actions::handle_action;
use peligames_addon_kit::native_ui::{
    Category, Choice, Control, Section, StatusTone, Subpage as UiSubpage, SwitchStyle,
};
use serde_json::Value;

pub(super) fn filter_game_downloads<'a>(
    downloads: &'a [Download],
    game: Option<&GameView>,
) -> Vec<&'a Download> {
    let domain = game.map(effective_domain).unwrap_or_default();
    let mut filtered: Vec<&'a Download> = downloads
        .iter()
        .filter(|d| match (&d.game_id, game) {
            (Some(gid), Some(g)) => gid == &g.id,
            (Some(_), None) => false,
            (None, Some(_)) => !domain.is_empty() && d.domain.eq_ignore_ascii_case(&domain),
            (None, None) => true,
        })
        .collect();
    filtered.reverse();
    filtered
}

pub(super) fn is_active_status(status: &str) -> bool {
    matches!(
        status,
        "preparing"
            | "queued"
            | "downloading"
            | "importing"
            | "installing"
            | "authorizing"
            | "verifying"
            | "waiting"
    )
}

fn status_label(t: &UiText, status: &str) -> &'static str {
    match status {
        "preparing" => t.pick("Preparando", "Preparing"),
        "queued" => t.pick("Na fila", "Queued"),
        "downloading" => t.pick("Baixando", "Downloading"),
        "authorizing" => t.pick("Aguardando navegador", "Waiting for browser"),
        "waiting" => t.pick("Aguardando arquivo", "Waiting for file"),
        "verifying" => t.pick("Verificando arquivo", "Verifying archive"),
        "importing" => t.pick("Importando", "Importing"),
        "installing" => t.pick("Instalando", "Installing"),
        "imported" => t.pick("Importado", "Imported"),
        "installed" => t.pick("Instalado", "Installed"),
        "error" => t.pick("Erro", "Error"),
        "cancelled" => t.pick("Cancelado", "Cancelled"),
        _ => t.pick("Em andamento", "Processing"),
    }
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if b < MB {
        format!("{:.1} KB", b / KB)
    } else if b < GB {
        format!("{:.1} MB", b / MB)
    } else {
        format!("{:.2} GB", b / GB)
    }
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut out: String = text.chars().take(max_chars).collect();
    if text.chars().count() > max_chars {
        out.push('…');
    }
    out
}

fn bounded_action_id(prefix: &str, sid: &str, msid: Option<&str>) -> String {
    if let Some(m) = msid {
        let candidate = format!("{prefix}.{sid}.{m}");
        if candidate.len() <= 160 {
            return candidate;
        }
    }
    let short_sid: String = sid
        .chars()
        .take(160usize.saturating_sub(prefix.len() + 1))
        .collect();
    format!("{prefix}.{short_sid}")
}

pub(super) fn category(
    t: &UiText,
    game: Option<&GameView>,
    downloads: &[Download],
) -> Category {
    let game_downloads = filter_game_downloads(downloads, game);
    let active_count = game_downloads
        .iter()
        .filter(|d| is_active_status(&d.status))
        .count();

    let registered = api::nxm_handler_registered();
    let capture_controls = vec![
        Control::Toolbar {
            text: t.pick("Downloads Nexus", "Nexus Downloads").into(),
            controls: vec![Control::ToolButton {
                id: "dl.register_nxm".into(),
                icon: "connection-chainLinked".into(),
                label: t
                    .pick(
                        "Usar PeliGames nos links Nexus",
                        "Use PeliGames for Nexus links",
                    )
                    .into(),
                active: registered,
                enabled: true,
            }],
        },
        Control::StatusCard {
            icon: "nexus-mods".into(),
            tone: StatusTone::Accent,
            title: t
                .pick("Nexus Mods no navegador", "Nexus Mods in your browser")
                .into(),
            subtitle: t
                .pick(
                    "Use Mod Manager Download no Nexus para enviar o arquivo a este jogo.",
                    "Use Mod Manager Download on Nexus to send the file to this game.",
                )
                .into(),
            body: vec![Control::Switch {
                appearance: SwitchStyle::Rail,
                id: "dl.watch".into(),
                label: t
                    .pick("Monitorar pasta Downloads", "Watch Downloads folder")
                    .into(),
                hint: String::new(),
                enabled: true,
                checked: api::watch_enabled(),
                on: "true".into(),
                off: "false".into(),
            }],
            actions: vec![Control::Link {
                label: t.pick("Abrir Nexus Mods", "Open Nexus Mods").into(),
                url: "https://www.nexusmods.com/".into(),
            }],
        },
    ];

    let mut queue_controls = Vec::new();
    if game_downloads.is_empty() {
        queue_controls.push(Control::Callout {
            icon: "download".into(),
            title: t
                .pick(
                    "Nenhum download para este jogo",
                    "No downloads for this game",
                )
                .into(),
            subtitle: String::new(),
            items: Vec::new(),
            actions: Vec::new(),
        });
    } else {
        for d in game_downloads.iter().take(24) {
            let sid = safe_id(&d.id);
            let mut body = Vec::new();
            if is_active_status(&d.status) {
                // Queued jobs may already know the archive size, but haven't started transferring.
                let (current, total, detail) = if d.status == "downloading" {
                    let total = d.total.unwrap_or_default();
                    let received = format_bytes(d.received);
                    let detail = if total > 0 {
                        format!("{received} / {}", format_bytes(total))
                    } else {
                        received
                    };
                    (d.received, total, detail)
                } else {
                    (0, 0, String::new())
                };
                body.push(Control::Progress {
                    label: String::new(),
                    detail,
                    current,
                    total,
                });
            }
            if let Some(error) = &d.error {
                body.push(Control::Text {
                    label: String::new(),
                    text: truncate_chars(error, 280),
                });
            } else if d.status == "imported" {
                body.push(Control::Text {
                    label: String::new(),
                    text: t
                        .pick(
                            "Confira os requisitos na aba Mods antes de instalar.",
                            "Check the requirements in Mods before installing.",
                        )
                        .into(),
                });
            }

            let mut row_actions = Vec::new();
            if d.status == "waiting" && d.game_id.is_none() {
                if let Some(g) = game {
                    row_actions.push(Control::Button {
                        id: bounded_action_id("dl.start", &sid, Some(&safe_id(&g.id))),
                        label: t.pick("Iniciar neste jogo", "Start for this game").into(),
                        enabled: true,
                        danger: false,
                        confirmation: None,
                    });
                }
            }
            let can_reopen = d.status == "authorizing"
                || (d.status == "error"
                    && d.file_id > 0
                    && d.received == 0
                    && d.mod_entry_id.is_none());
            if can_reopen {
                row_actions.push(Control::Button {
                    id: bounded_action_id("dl.open_browser", &sid, None),
                    label: t.pick("Abrir no navegador", "Open in browser").into(),
                    enabled: true,
                    danger: false,
                    confirmation: None,
                });
            }
            if d.status == "authorizing" {
                row_actions.push(Control::FilePicker {
                    id: bounded_action_id("dl.import_manual", &sid, None),
                    label: t.pick("Importar arquivo", "Import archive").into(),
                    hint: String::new(),
                    extensions: vec![
                        "zip".into(),
                        "7z".into(),
                        "rar".into(),
                        "fbmod".into(),
                        "pak".into(),
                        "dll".into(),
                    ],
                    directory: false,
                    enabled: true,
                });
            }
            if let Some(ref reqs) = d.requirements {
                if !reqs.items.is_empty() || reqs.error.is_some() {
                    let req_label = if reqs.items.is_empty() {
                        t.pick("Requisitos", "Requirements").into()
                    } else {
                        format!(
                            "{} ({})",
                            t.pick("Requisitos", "Requirements"),
                            reqs.items.len()
                        )
                    };
                    row_actions.push(Control::Button {
                        id: bounded_action_id("dl.reqs", &sid, None),
                        label: req_label,
                        enabled: true,
                        danger: false,
                        confirmation: None,
                    });
                }
            }
            let mut installed_flag = false;
            if let (Some(mid), Some(g)) = (&d.mod_entry_id, game) {
                if let Some(m) = g.mods.iter().find(|m| &m.id == mid) {
                    installed_flag = m.installed;
                    let msid = safe_id(mid);
                    if !m.installed {
                        row_actions.push(Control::Button {
                            id: bounded_action_id("dl.install", &sid, Some(&msid)),
                            label: t.pick("Instalar mod", "Install mod").into(),
                            enabled: !g.running,
                            danger: false,
                            confirmation: None,
                        });
                    }
                    row_actions.push(Control::Button {
                        id: bounded_action_id("dl.view_mod", &sid, Some(&msid)),
                        label: t.pick("Visualizar mod", "View mod").into(),
                        enabled: true,
                        danger: false,
                        confirmation: None,
                    });
                }
            }
            if matches!(
                d.status.as_str(),
                "queued" | "authorizing" | "waiting" | "downloading" | "error"
            ) {
                row_actions.push(Control::Button {
                    id: bounded_action_id("dl.cancel", &sid, None),
                    label: t.pick("Cancelar", "Cancel").into(),
                    enabled: true,
                    danger: true,
                    confirmation: None,
                });
            }

            let row_label = match d.collection.as_deref().filter(|s| !s.trim().is_empty()) {
                Some(col) => format!(
                    "{} · {}",
                    truncate_chars(&d.name, 160),
                    truncate_chars(col, 60)
                ),
                None => truncate_chars(&d.name, 200),
            };
            queue_controls.push(download_card(
                t,
                game,
                row_label,
                &d.status,
                installed_flag,
                body,
                row_actions,
            ));
        }
    }

    let sections = vec![
        Section {
            title: String::new(),
            columns: false,
            controls: capture_controls,
        },
        Section {
            title: String::new(),
            columns: false,
            controls: queue_controls,
        },
    ];
    let label = if active_count > 0 {
        format!("Downloads ({active_count})")
    } else {
        "Downloads".into()
    };

    Category {
        id: "downloads".into(),
        label,
        icon: "download".into(),
        hint: String::new(),
        enabled: true,
        hide_header: true,
        sections,
    }
}

fn download_card(
    t: &UiText,
    game: Option<&GameView>,
    title: String,
    status: &str,
    installed: bool,
    body: Vec<Control>,
    actions: Vec<Control>,
) -> Control {
    let (icon, tone) = match status {
        "installed" | "imported" => ("connection-check", StatusTone::Success),
        "error" => ("hub-info", StatusTone::Danger),
        "cancelled" => ("library-stop", StatusTone::Muted),
        _ => ("download", StatusTone::Accent),
    };
    let status = status_label(t, if installed { "installed" } else { status });
    let subtitle = match game {
        Some(g) => format!("{} · {status}", g.name),
        None => status.into(),
    };
    Control::StatusCard {
        icon: icon.into(),
        tone,
        title,
        subtitle,
        body,
        actions,
    }
}

pub(super) fn requirements_subpage(
    t: &UiText,
    game: &GameView,
    title: &str,
    domain: &str,
    mod_id: u64,
    requirements: &Value,
) -> UiSubpage {
    let mut sections = Vec::new();
    if !domain.is_empty() && mod_id > 0 {
        sections.push(Section {
            title: String::new(),
            columns: false,
            controls: vec![Control::Inline {
                controls: vec![Control::Link {
                    label: t.pick("Abrir página no Nexus", "Open on Nexus").into(),
                    url: format!("https://www.nexusmods.com/{domain}/mods/{mod_id}"),
                }],
            }],
        });
    }
    sections.push(requirements_section(t, game, requirements, domain));
    UiSubpage {
        title: format!("{}: {title}", t.pick("Requisitos", "Requirements")),
        subtitle: game.name.clone(),
        breadcrumbs: vec![
            Choice {
                value: "dialog.close".into(),
                label: "Downloads".into(),
            },
            Choice {
                value: String::new(),
                label: truncate_chars(title, 60),
            },
        ],
        back_id: "dialog.close".into(),
        back_label: t.pick("Voltar", "Back").into(),
        fullscreen: false,
        sections,
    }
}
