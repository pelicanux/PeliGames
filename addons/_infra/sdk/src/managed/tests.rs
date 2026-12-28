use super::{versions::now, Activity, Component, Operation, Particular, State, Status, Versions};
use crate::native_ui::{validate, Category, Control, Section, StatusTone, View};
use std::{collections::BTreeSet, path::Path};

const ID: &str = "management.tool";

fn component<'a>(installed: Option<&'a str>, latest: Option<&'a str>) -> Component<'a> {
    Component {
        id: ID,
        language: "pt-BR",
        title: "Tool",
        text: "What it is for.",
        installed,
        latest,
        checked: latest.map(|_| now() - 7200),
        status: Status::default(),
        folder: Path::new("/components/tool"),
        repair_question: "Baixar de novo?",
        remove_question: "Remover?",
        details: Vec::new(),
    }
}

struct Shown {
    badge: String,
    detail: String,
    tone: StatusTone,
    message: Option<String>,
    /// Buttons by `id`, with the label, whether they respond and whether they ask first.
    buttons: Vec<(String, String, bool, bool)>,
    folder: bool,
}

impl Shown {
    fn labels(&self) -> Vec<&str> {
        self.buttons.iter().map(|own| own.1.as_str()).collect()
    }
}

fn show(component: Component) -> Shown {
    show_of(component, Particular::default())
}

fn show_of(component: Component, own: Particular) -> Shown {
    let card = component.card_of(own);
    let mut view = View::default();
    view.categories.push(Category {
        id: "management".into(),
        label: String::new(),
        icon: String::new(),
        hint: String::new(),
        enabled: true,
        hide_header: false,
        sections: vec![Section {
            controls: vec![card.clone()],
            ..Default::default()
        }],
    });
    validate(&view).unwrap();
    let Control::StatusCard {
        tone,
        body,
        actions,
        ..
    } = card
    else {
        panic!("the card is a status card");
    };
    let mut shown = Shown {
        badge: String::new(),
        detail: String::new(),
        tone,
        message: None,
        buttons: Vec::new(),
        folder: false,
    };
    // Every button is in the row of the actions, and the state is above it.
    let is_button = |own: &Control| matches!(own, Control::LabeledButton { .. });
    assert!(!body.iter().any(is_button));
    let mut controls = body;
    controls.extend(actions);
    while !controls.is_empty() {
        match controls.remove(0) {
            Control::StatusStrip { badge, detail, .. } => {
                (shown.badge, shown.detail) = (badge, detail)
            }
            Control::Text { text, .. } => shown.message = Some(text),
            Control::LabeledButton {
                id,
                label,
                enabled,
                confirmation,
                ..
            } => shown
                .buttons
                .push((id, label, enabled, confirmation.is_some())),
            Control::FolderButton { .. } => shown.folder = true,
            _ => {}
        }
    }
    shown
}

#[test]
fn the_main_button_follows_the_versions() {
    let missing = show(component(None, Some("2")));
    assert_eq!(missing.badge, "Não instalado");
    assert_eq!(missing.detail, "Disponível: 2 · verificado há 2 h");
    assert_eq!(missing.labels(), ["Baixar", "Verificar atualização"]);
    assert!(!missing.folder && matches!(missing.tone, StatusTone::Muted));

    let outdated = show(component(Some("1"), Some("2")));
    assert_eq!(outdated.badge, "Atualização disponível");
    assert_eq!(
        outdated.detail,
        "Instalada: 1 · Disponível: 2 · verificado há 2 h"
    );
    let labels = [
        "Atualizar para 2",
        "Verificar atualização",
        "Reparar",
        "Remover",
    ];
    assert_eq!(outdated.labels(), labels);
    assert!(outdated.folder);
    let asks: Vec<_> = outdated.buttons.iter().map(|own| own.3).collect();
    assert_eq!(asks, [false, false, true, true]);

    let current = show(component(Some("2"), Some("2")));
    assert_eq!(current.badge, "Em dia");
    assert_eq!(current.detail, "Versão 2 · verificado há 2 h");
    assert_eq!(current.labels(), labels[1..]);
    assert!(matches!(current.tone, StatusTone::Success));
}

#[test]
fn a_version_that_nobody_told_is_not_invented() {
    let never = show(component(Some(""), None));
    assert_eq!(never.badge, "Instalado");
    assert_eq!(
        never.detail,
        "Instalada: desconhecida · Disponível: ainda não verificada"
    );
    let offline = Status {
        unanswered: true,
        ..Default::default()
    };
    let mut own = component(None, None);
    own.status = offline.clone();
    let silent = show(own);
    assert_eq!(
        silent.detail,
        "Disponível: não foi possível verificar agora"
    );
    assert_eq!(silent.labels()[0], "Baixar");
    let mut own = component(Some("1"), Some("1"));
    own.status = offline;
    let remembered = show(own);
    assert_eq!(remembered.badge, "Em dia");
    assert!(remembered
        .detail
        .ends_with("Versão 1 · não foi possível verificar agora · verificado há 2 h"));
    let mut own = component(None, None);
    own.checked = Some(now());
    own.language = "en";
    assert_eq!(show(own).detail, "Available: none published");
}

#[test]
fn work_and_its_result_take_the_place_of_the_state() {
    let activity = Activity::default();
    let with = |installed, latest| {
        let mut own = component(installed, latest);
        own.status = activity.status(ID);
        own
    };
    let work = activity.begin(&[ID], Operation::Download);
    assert!(activity.running() && !activity.may_check(ID));
    assert_eq!(
        with(None, Some("2")).state(),
        State::Working(Operation::Download)
    );
    let working = show(with(None, Some("2")));
    assert_eq!(working.badge, "Baixando");
    // The button stays where it was pressed, and shows the progress.
    assert_eq!(working.buttons[0].0, "management.tool.download.primary");
    assert!(working.buttons.iter().all(|own| !own.2));

    work.finish(Err("Sem internet.".into()));
    assert!(!activity.running());
    let failed = show(with(None, Some("2")));
    assert_eq!(failed.badge, "Falhou");
    assert_eq!(failed.message.as_deref(), Some("Sem internet."));
    assert_eq!(failed.labels()[0], "Tentar de novo");

    activity.begin(&[ID], Operation::Download).finish(Ok(()));
    let done = show(with(Some("2"), Some("2")));
    assert_eq!(done.badge, "Em dia");
    assert!(done.message.unwrap().starts_with("Pronto"));

    let failure = Err("Sem espaço.".to_owned());
    activity.begin(&[ID], Operation::Repair).finish(failure);
    let failed = show(with(Some("2"), Some("2")));
    // Trying again is the button that failed, in its place.
    assert_eq!(
        failed.labels(),
        ["Verificar atualização", "Tentar de novo", "Remover"]
    );
    activity.forget(ID);
    assert_eq!(activity.status(ID), Status::default());
}

#[test]
fn one_question_is_about_several_components_and_does_not_stop_a_download() {
    let activity = Activity::default();
    let question = activity.begin(&[ID, "other"], Operation::Check);
    assert!(activity.status("other").checking && !activity.may_check(ID));
    let mut own = component(Some("1"), Some("1"));
    own.status = activity.status(ID);
    assert!(own.detail_is("Versão 1 · verificando…"));
    let download = activity.begin(&[ID], Operation::Download);
    question.finish(Err(String::new()));
    let status = activity.status(ID);
    assert!(status.unanswered && !status.checking && status.failed.is_none());
    assert_eq!(status.working, Some(Operation::Download));
    // An origin that did not answer is not asked again by itself right away.
    assert!(!activity.may_check("other") && activity.may_check("third"));
    drop(download);
    assert_eq!(activity.status(ID).working, None);
}

impl Component<'_> {
    fn detail_is(self, expected: &str) -> bool {
        show(self).detail == expected
    }
}

#[test]
fn buttons_say_which_component_they_are_about() {
    let mut ids = BTreeSet::new();
    for operation in Operation::ALL {
        let id = operation.id(ID);
        assert_eq!(Operation::of(&id), Some((ID, operation)));
        assert!(ids.insert(id));
    }
    assert_eq!(Operation::of("game.remove.now"), None);
    assert_eq!(Operation::of(".check"), None);
}

#[test]
fn the_last_answer_survives_the_service() {
    let folder = std::env::temp_dir().join(format!("peligames-managed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let file = folder.join("component/versions.json");
    assert_eq!(Versions::read(&file), None);
    let answer = Versions::answered([("tool".to_owned(), "2".to_owned())]);
    answer.save(&file).unwrap();
    assert_eq!(Versions::read(&file), Some(answer.clone()));
    assert_eq!(
        std::fs::read_dir(file.parent().unwrap()).unwrap().count(),
        1
    );
    assert!(answer.is_recent());
    for checked in [now() - 7 * 3600, now() + 3600] {
        let other = Versions {
            checked,
            ..answer.clone()
        };
        assert!(!other.is_recent());
    }
    std::fs::write(&file, "{").unwrap();
    assert_eq!(Versions::read(&file), None);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn stopping_brings_back_the_state_that_was_there() {
    let activity = Activity::default();
    let shown = || {
        let mut own = component(Some("1"), Some("2"));
        own.status = activity.status(ID);
        show(own)
    };
    let before = shown();
    let id = Operation::Cancel.id(ID);
    assert_eq!(Operation::of(&id), Some((ID, Operation::Cancel)));

    activity.begin(&[ID], Operation::Download).cancel();
    let after = shown();
    assert_eq!(
        (&after.badge, &after.detail),
        (&before.badge, &before.detail)
    );
    assert_eq!(after.buttons, before.buttons);
    assert_eq!(after.message.unwrap(), "Cancelado. Nada foi alterado.");

    activity.begin(&[ID], Operation::Check).cancel();
    let after = shown();
    assert!(after.message.is_none() && after.detail.contains("· verificação cancelada ·"));

    // The next work forgets it.
    let _work = activity.begin(&[ID], Operation::Check);
    assert!(!shown().detail.contains("cancelada"));
}

#[test]
fn a_component_can_have_something_of_its_own() {
    let own = Particular {
        incomplete: true,
        ..Default::default()
    };
    let damaged = show_of(component(Some("2"), Some("2")), own);
    assert_eq!(damaged.badge, "Arquivos incompletos");
    assert!(matches!(damaged.tone, StatusTone::Danger));
    assert_eq!(
        damaged.labels(),
        ["Reparar", "Verificar atualização", "Remover"]
    );
    assert!(!damaged.buttons[0].3);
    let outdated = show_of(component(Some("1"), Some("2")), own);
    assert_eq!(outdated.labels()[0], "Atualizar para 2");

    let own = Particular {
        fixed: true,
        ..Default::default()
    };
    let missing = show_of(component(None, Some("2")), own);
    assert_eq!(missing.labels(), ["Baixar"]);
    let fixed = "2 · definida por esta versão do add-on";
    assert_eq!(missing.detail, format!("Disponível: {fixed}"));
    let stored = show_of(component(Some("2"), Some("2")), own);
    assert_eq!(stored.badge, "Instalado");
    assert_eq!(stored.detail, format!("Versão {fixed}"));
    assert_eq!(stored.labels(), ["Reparar", "Remover"]);
    let old = show_of(component(Some("1"), Some("2")), own);
    assert_eq!(old.detail, format!("Instalada: 1 · Disponível: {fixed}"));
    assert_eq!(old.badge, "Atualização disponível");

    let own = Particular {
        in_use: true,
        locked: true,
        ..Default::default()
    };
    let open = show_of(component(Some("1"), Some("2")), own);
    assert!(open.folder && !open.labels().contains(&"Remover"));
    assert!(open.buttons.iter().all(|own| !own.2));
}
