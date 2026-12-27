//! Per-game installation review. Downloads and deployment priorities are independent.
use super::{
    catalog::{browse::effective_domain, queue_graph::parse_nexus_mod_link},
    mod_dialogs, rpc_err,
    state::{FomodDraft, Subpage},
    Service, UiText,
};
use crate::commands::api::{self, GameView, ModView};
use peligames_addon_kit::native_ui::{Control, Section, StatusTone};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const MAX_STEPS: usize = 24;
const CLOSE: &str = "install.review.close";
const APPLY: &str = "install.review.apply.primary";
const CONTINUE: &str = "install.review.options.primary";

pub(super) struct Sequence {
    pub(super) background: Option<Subpage>,
    order: Vec<String>,
    index: usize,
}
impl Sequence {
    fn current(&self) -> &str {
        &self.order[self.index]
    }
}

fn optional(notes: &str) -> bool {
    notes
        .split(|c: char| !c.is_alphabetic())
        .any(|word| word.eq_ignore_ascii_case("optional") || word.eq_ignore_ascii_case("opcional"))
}

fn required(game: &GameView, item: &ModView) -> Vec<(String, u64, String, String)> {
    let domain = effective_domain(game);
    item.requirements
        .items
        .iter()
        .filter_map(|req| {
            if req.kind != "nexus" || optional(&req.notes) {
                return None;
            }
            let url = req.url.as_deref()?;
            let (target, id) = parse_nexus_mod_link(url)?;
            (target.eq_ignore_ascii_case(&domain) && item.mod_id != Some(id))
                .then(|| (target, id, req.name.clone(), url.to_owned()))
        })
        .collect()
}

fn local<'a>(game: &'a GameView, domain: &str, id: u64) -> Option<&'a ModView> {
    game.mods
        .iter()
        .filter(|item| {
            item.mod_id == Some(id)
                && item
                    .domain
                    .as_deref()
                    .is_some_and(|d| d.eq_ignore_ascii_case(domain))
        })
        .min_by_key(|item| (!item.installed, !item.enabled))
}

fn active(item: &ModView) -> bool {
    item.installed && item.enabled
}

fn satisfied(game: &GameView, domain: &str, id: u64) -> bool {
    local(game, domain, id).is_some_and(active)
        || game
            .detected_mods
            .iter()
            .any(|item| item.mod_id == Some(id) && item.enabled)
        || game
            .frameworks
            .iter()
            .any(|item| item.mod_id == id && item.installed)
}

struct Planner<'a> {
    t: &'a UiText,
    service: &'a Service,
    game: &'a GameView,
    visiting: BTreeSet<String>,
    order: Vec<String>,
}

impl Planner<'_> {
    fn visit(&mut self, item: &ModView) -> Result<(), String> {
        if self.order.contains(&item.id) {
            return Ok(());
        }
        if !self.visiting.insert(item.id.clone()) {
            return Err(format!(
                "{}: {}",
                item.name,
                self.t.pick("os requisitos dele dependem dele mesmo.", "its requirements depend on itself.")
            ));
        }
        if self.order.len() + self.visiting.len() > MAX_STEPS {
            return Err(self.t.pick("Este mod precisa de requisitos demais para instalar de uma vez.", "This mod needs too many requirements to install at once.").into());
        }
        let mut targets: Vec<_> = required(self.game, item)
            .into_iter()
            .map(|(domain, id, _, _)| (domain, id))
            .collect();
        if !item.installed {
            let plan = self
                .service
                .rt
                .block_on(api::plan_mod(&self.game.id, &item.id, None))?;
            let domain = effective_domain(self.game);
            targets.extend(
                plan.missing
                    .into_iter()
                    .map(|framework| (domain.clone(), framework.mod_id)),
            );
        }
        for (domain, id) in targets {
            if satisfied(self.game, &domain, id) {
                continue;
            }
            if let Some(dependency) = local(self.game, &domain, id).filter(|dep| dep.id != item.id)
            {
                self.visit(dependency)?;
            }
        }
        self.visiting.remove(&item.id);
        self.order.push(item.id.clone());
        Ok(())
    }
}

pub(super) fn start(service: &mut Service, game_id: &str, mod_id: &str, t: &UiText) -> Result<(), String> {
    let game = service
        .rt
        .block_on(api::get_game(game_id))?
        .ok_or(t.pick("Jogo não encontrado.", "Game not found."))?;
    if game.running {
        return Err(t.pick("Feche o jogo antes de instalar mods.", "Close the game before installing mods.").into());
    }
    let item = game
        .mods
        .iter()
        .find(|item| item.id == mod_id)
        .ok_or(t.pick("Mod não encontrado.", "Mod not found."))?;
    let mut planner = Planner {
        t,
        service,
        game: &game,
        visiting: BTreeSet::new(),
        order: Vec::new(),
    };
    planner.visit(item)?;
    let order = planner.order;
    service.state.install_sequence = Some(Sequence {
        background: service.state.subpage.take(),
        order,
        index: 0,
    });
    Ok(())
}

fn unmet(game: &GameView, item: &ModView) -> Vec<(String, String)> {
    required(game, item)
        .into_iter()
        .filter(|(domain, id, _, _)| !satisfied(game, domain, *id))
        .map(|(_, _, name, url)| (name, url))
        .collect()
}

pub(super) fn finished_step(service: &mut Service) {
    service.state.subpage = None;
    if let Some(sequence) = &mut service.state.install_sequence {
        sequence.index += 1;
        if sequence.index == sequence.order.len() {
            close(service);
        }
    }
}

fn close(service: &mut Service) {
    if let Some(sequence) = service.state.install_sequence.take() {
        service.state.subpage = sequence.background;
    }
}

pub(super) fn handle_action(
    service: &mut Service,
    game_id: &str,
    id: &str,
    t: &UiText,
) -> Result<Option<Value>, peligames_addon_kit::protocol::RpcError> {
    if id == CLOSE {
        close(service);
        return Ok(Some(json!({ "ok": true })));
    }
    if !matches!(id, APPLY | CONTINUE) {
        return Ok(None);
    }
    let Some(sequence) = &service.state.install_sequence else {
        return Ok(None);
    };
    let mod_id = sequence.current().to_owned();
    let game = service
        .rt
        .block_on(api::get_game(game_id))
        .map_err(|e| rpc_err(&e))?
        .ok_or_else(|| rpc_err(t.pick("Jogo não encontrado.", "Game not found.")))?;
    let item = game
        .mods
        .iter()
        .find(|m| m.id == mod_id)
        .ok_or_else(|| rpc_err(t.pick("Mod não encontrado.", "Mod not found.")))?;
    if game.running || !unmet(&game, item).is_empty() {
        return Err(rpc_err(t.pick(
            "Feche o jogo e instale os requisitos que faltam antes de avançar.",
            "Close the game and install the missing requirements first.",
        )));
    }
    if item.installed {
        if !item.enabled {
            let game_id = game_id.to_owned();
            return super::deployment_job::start(service, true, async move {
                api::set_mod_enabled(&game_id, &mod_id, true).await
            });
        }
        finished_step(service);
        return Ok(Some(json!({ "ok": true })));
    }
    let plan = service
        .rt
        .block_on(api::plan_mod(game_id, &mod_id, None))
        .map_err(|e| rpc_err(&e))?;
    if !plan.missing.is_empty() {
        return Err(rpc_err(t.pick(
            "Instale os componentes que este mod exige antes de avançar.",
            "Install the components this mod needs first.",
        )));
    }
    if !plan.issues.is_empty() {
        service.state.subpage = Some(Subpage::ManualRoot {
            mod_id,
            source: String::new(),
        });
    } else if plan.fomod.is_some() || !plan.originals.is_empty() {
        service.state.subpage = Some(Subpage::Fomod(FomodDraft {
            mod_id,
            mod_name: item.name.clone(),
            step: 0,
            selected: plan.selection.into_iter().collect(),
            selection_initialized: true,
        }));
    } else {
        let game_id = game_id.to_owned();
        return super::deployment_job::start(service, true, async move {
            api::install_mod(&game_id, &mod_id, None).await
        });
    }
    Ok(Some(json!({ "ok": true })))
}

pub(super) fn dialog_section(t: &UiText, service: &Service, game: &GameView) -> Option<Section> {
    let sequence = service.state.install_sequence.as_ref()?;
    let mut controls = Vec::new();
    let mut footer = Vec::new();
    let current = game.mods.iter().find(|item| item.id == sequence.current());
    for (index, id) in sequence.order.iter().enumerate() {
        let item = game.mods.iter().find(|item| &item.id == id);
        let (icon, tone, status) = if index < sequence.index {
            (
                "connection-check",
                StatusTone::Success,
                t.pick("Concluído", "Done"),
            )
        } else if index == sequence.index {
            (
                "download",
                StatusTone::Accent,
                t.pick("Etapa atual", "Current step"),
            )
        } else {
            (
                "download",
                StatusTone::Muted,
                t.pick("Aguardando", "Waiting"),
            )
        };
        controls.push(Control::StatusCard {
            icon: icon.into(),
            tone,
            title: format!(
                "{}. {}",
                index + 1,
                item.map_or(id.as_str(), |item| item.name.as_str())
            ),
            subtitle: format!(
                "{} · {status}",
                if index + 1 == sequence.order.len() {
                    t.pick("Mod principal", "Main mod")
                } else {
                    t.pick("Requisito", "Requirement")
                }
            ),
            body: Vec::new(),
            actions: Vec::new(),
        });
    }
    let editor = match &service.state.subpage {
        Some(Subpage::Fomod(draft)) => {
            Some(mod_dialogs::fomod_subpage(t, &service.rt, game, draft))
        }
        Some(Subpage::ManualRoot { mod_id, source }) => Some(mod_dialogs::manual_root_subpage(
            t,
            &service.rt,
            game,
            mod_id,
            source,
        )),
        _ => None,
    };
    if let Some(editor) = editor {
        for control in editor
            .sections
            .into_iter()
            .flat_map(|section| section.controls)
        {
            if matches!(&control, Control::Button { id, .. } if id == "mods.fomod.apply.primary") {
                footer.push(control);
            } else {
                controls.push(control);
            }
        }
    } else if let Some(item) = current {
        let mut missing = unmet(game, item);
        let mut options = false;
        let mut can_apply = !game.running;
        if !item.requirements.complete {
            controls.push(Control::Text {
                label: String::new(),
                text: t
                    .pick(
                        "Alguns requisitos precisam ser conferidos na página do mod.",
                        "Review unverified requirements on the mod page.",
                    )
                    .into(),
            });
        }
        if !item.installed {
            match service.rt.block_on(api::plan_mod(&game.id, &item.id, None)) {
                Ok(plan) => {
                    for framework in plan.missing {
                        if !missing.iter().any(|(_, url)| url == &framework.url) {
                            missing.push((framework.name, framework.url));
                        }
                    }
                    options = plan.fomod.is_some()
                        || !plan.originals.is_empty()
                        || !plan.issues.is_empty();
                }
                Err(error) => {
                    can_apply = false;
                    controls.push(Control::Text {
                        label: String::new(),
                        text: error.chars().take(500).collect(),
                    });
                }
            }
        }
        can_apply &= missing.is_empty();
        for (name, url) in missing.into_iter().take(MAX_STEPS) {
            controls.push(Control::Row {
                label: name,
                text: t
                    .pick(
                        "Instale este requisito antes de avançar.",
                        "Install this requirement before continuing.",
                    )
                    .into(),
                controls: url
                    .starts_with("https://")
                    .then(|| Control::Link {
                        label: t.pick("Abrir requisito", "Open requirement").into(),
                        url,
                    })
                    .into_iter()
                    .collect(),
            });
        }
        let action = if options {
            t.pick("Escolher opções", "Choose options")
        } else if item.installed {
            t.pick("Ativar", "Enable")
        } else {
            t.pick("Instalar", "Install")
        };
        footer.push(Control::Button {
            id: if options { CONTINUE } else { APPLY }.into(),
            label: format!("{action} ({}/{})", sequence.index + 1, sequence.order.len()),
            enabled: can_apply,
            danger: false,
            confirmation: None,
        });
    }
    Some(Section {
        title: String::new(),
        columns: false,
        controls: vec![Control::Dialog {
            title: t.pick("Revisar instalação", "Review installation").into(),
            icon: "download".into(),
            close_id: CLOSE.into(),
            close_label: t.pick("Fechar", "Close").into(),
            wide: sequence.order.len() > 5,
            controls,
            footer,
        }],
    })
}
