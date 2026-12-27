use super::{blockers::Blocker, *};
use peligames_addon_kit::native_ui::{Executable, Selection};
use serde_json::json;

fn launch() -> Launch {
    Launch {
        supported: true,
        executable: Executable {
            bits: Some(64),
            windows: true,
        },
        ..Default::default()
    }
}

fn context(launch: Launch) -> Context {
    Context {
        game_id: Some("game".into()),
        launch: Some(launch),
        ..Default::default()
    }
}

fn on(launch: Launch) -> Launch {
    Launch {
        selection: Some(Selection {
            enabled: true,
            data: json!({"enabled": true}),
        }),
        ..launch
    }
}

fn has_switch(controls: &[Control]) -> Option<bool> {
    controls.iter().find_map(|control| match control {
        Control::SettingRow { controls, .. } => match &controls[..] {
            [Control::Switch { enabled, .. }] => Some(*enabled),
            _ => None,
        },
        _ => None,
    })
}

fn cards(controls: &[Control]) -> usize {
    let card = |control: &&Control| matches!(control, Control::StatusCard { .. });
    controls.iter().filter(card).count()
}

fn notes(controls: &[Control]) -> Vec<&str> {
    let note = |control| match control {
        &Control::AccentNote { ref text, .. } => Some(text.as_str()),
        _ => None,
    };
    controls.iter().filter_map(note).collect()
}

#[test]
fn each_obstacle_takes_the_place_of_the_switch_and_refuses_the_action() {
    let t = Text::new("en");
    let options = |id: &str| Launch {
        options: vec!["gamemode".into(), id.into()],
        ..launch()
    };
    for (launch, blocker) in [
        (options("mlfg"), Blocker::OtherGenerator),
        (options("optiscaler"), Blocker::OtherGenerator),
        (
            Launch {
                flatpak: true,
                supported: false,
                ..launch()
            },
            Blocker::Flatpak,
        ),
        (
            Launch {
                executable: Executable {
                    bits: Some(32),
                    windows: false,
                },
                ..launch()
            },
            Blocker::Linux32,
        ),
        (
            Launch {
                supported: false,
                ..launch()
            },
            Blocker::Unregistered,
        ),
        (
            Launch {
                monitoring: true,
                ..launch()
            },
            Blocker::MissingMangoHud,
        ),
    ] {
        let off = context(launch.clone());
        let game = Game::inspect(&off, true, || false);
        assert_eq!(game.blocker, Some(blocker));
        let controls = activation(t, &game);
        assert_eq!((cards(&controls), has_switch(&controls)), (1, None));
        assert!(action(t, &game, ENABLED, "on").is_err());

        // Turning it off stays possible whenever the launcher can save it.
        let supported = launch.supported;
        let on = context(on(launch));
        let game = Game::inspect(&on, true, || false);
        let controls = activation(t, &game);
        assert_eq!(
            (cards(&controls), has_switch(&controls)),
            (1, Some(supported))
        );
        let next = action(t, &game, ENABLED, "off").unwrap().unwrap();
        assert!(!next.enabled);
    }
}

#[test]
fn only_the_most_important_obstacle_is_shown() {
    let everything = on(Launch {
        flatpak: true,
        supported: false,
        monitoring: true,
        options: vec!["mlfg".into()],
        ..Default::default()
    });
    let mut context = context(everything);
    context.running = true;
    let blocker = |context: &Context, ready| Game::inspect(context, ready, || false).blocker;
    assert_eq!(blocker(&context, false), Some(Blocker::Running));
    context.running = false;
    assert_eq!(blocker(&context, false), Some(Blocker::MissingComponent));
    assert_eq!(blocker(&context, true), Some(Blocker::OtherGenerator));
    context.launch.as_mut().unwrap().options.clear();
    assert_eq!(blocker(&context, true), Some(Blocker::Flatpak));
    context.launch = None;
    assert_eq!(blocker(&context, true), Some(Blocker::OldLauncher));
    let game = Game::inspect(&context, true, || true);
    assert_eq!(has_switch(&activation(Text::new("en"), &game)), None);
    assert!(action(Text::new("en"), &game, ENABLED, "on").is_err());
}

#[test]
fn a_compatible_game_gets_no_advice_and_the_others_get_one_line() {
    let t = Text::new("en");
    let bits = |bits, windows| Launch {
        executable: Executable { bits, windows },
        ..launch()
    };
    let competing = Launch {
        competing: vec!["MAKO".into()],
        ..bits(Some(32), true)
    };
    for (launch, expected) in [
        (launch(), None),
        (bits(Some(64), false), None),
        (bits(Some(32), true), Some("note_wow64")),
        (bits(None, false), Some("note_unknown")),
        (competing, Some("note_competing")),
    ] {
        let context = context(launch);
        let game = Game::inspect(&context, true, || panic!("monitoring is off"));
        let controls = activation(t, &game);
        assert_eq!(has_switch(&controls), Some(true));
        assert_eq!(cards(&controls), 0);
        let expected: Vec<_> = expected.map(|key| t.get(key)).into_iter().collect();
        assert_eq!(notes(&controls), expected);
    }
}

#[test]
fn an_open_game_keeps_its_choices_visible_and_locked() {
    let mut context = context(on(launch()));
    context.running = true;
    let game = Game::inspect(&context, true, || true);
    let pages = categories(Text::new("en"), &game);
    assert_eq!(has_switch(&pages[0].sections[0].controls), Some(false));
    let mut options = pages[1].sections.iter().flat_map(|part| &part.controls);
    assert!(matches!(options.next(), Some(Control::AccentNote { .. })));
    for control in options {
        let Control::SettingRow { controls, .. } = control else {
            panic!("only rows are expected: {control:?}");
        };
        assert!(matches!(
            controls[0],
            Control::SegmentedOptions { enabled: false, .. }
                | Control::Switch { enabled: false, .. }
                | Control::Text { .. }
        ));
    }
}

#[test]
fn options_are_limited_and_restoring_them_keeps_afmf_on() {
    let t = Text::new("en");
    let mut context = context(on(launch()));
    let change = |context: &Context, id: &str, value: &str| {
        action(t, &Game::inspect(context, true, || true), id, value)
    };
    for (typed, saved) in [("45", 45), ("999", 240), ("-3", 0), ("59.6", 60)] {
        let next = change(&context, "game.tuning.min_fps", typed).unwrap();
        assert_eq!(next.unwrap().min_fps, saved);
    }
    for unchanged in ["", "abc", "30"] {
        let next = change(&context, "game.tuning.min_fps", unchanged).unwrap();
        assert!(next.is_none(), "{unchanged}");
    }
    for (id, value) in [
        ("game.tuning.performance_mode", "turbo"),
        ("game.tuning.hud_detect", "maybe"),
        ("game.tuning.unknown", "on"),
        ("game.unknown", "on"),
        (ENABLED, ""),
    ] {
        assert!(change(&context, id, value).is_err(), "{id}");
    }
    assert!(change(&context, "game.tuning.defaults", "")
        .unwrap()
        .is_none());
    context
        .launch
        .as_mut()
        .unwrap()
        .selection
        .as_mut()
        .unwrap()
        .data = json!({"min_fps": 60, "pacing": false});
    let restored = change(&context, "game.tuning.defaults", "").unwrap();
    let expected = Settings {
        enabled: true,
        ..Default::default()
    };
    assert_eq!(restored, Some(expected));
}
