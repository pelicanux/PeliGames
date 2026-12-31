use crate::{
    i18n::Translations,
    navigation::Route,
    screens::appimage::tests::{Computer, click, launcher},
};
use gpui::TestAppContext;
use peligames_desktop::achievements::{ALL, Deed, LEVELS, Record, find};

#[test]
fn every_trophy_and_level_has_its_texts() {
    for language in ["pt-BR", "en"] {
        let i18n = Translations::new(language);
        let keys =
            ALL.iter().flat_map(|one| ["name", "text"].map(|part| format!("{}_{part}", one.id)));
        for key in keys.chain((1..=LEVELS).map(|level| format!("level_{level}"))) {
            let text = i18n.section("trophies", &key);
            assert!(!text.is_empty() && text != key, "{language}: {key}");
        }
    }
}

#[gpui::test]
fn a_new_trophy_is_told_and_opens_the_room(cx: &mut TestAppContext) {
    let (_profile, shell, _, cx) = launcher("trophies", Computer::default(), cx);
    shell.update(cx, |shell, cx| shell.achieve(Deed::PlayGame, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("trophy-notice").is_none(), "nothing counts before it is ready");

    shell.update(cx, |shell, cx| {
        shell.trophies.counting = true;
        shell.achieve(Deed::PlayGame, cx);
    });
    cx.run_until_parked();
    let root = shell.read_with(cx, |shell, _| shell.services.root().to_path_buf());
    assert!(Record::read(&root).unwrap().has(find("player_one").unwrap()), "it is written");
    click(cx, "trophy-notice");
    shell.read_with(cx, |shell, _| assert_eq!(shell.route, Route::Trophies));
    assert!(cx.debug_bounds("trophy-player_one").is_some());
    assert!(cx.debug_bounds("trophy-notice").is_none());

    click(cx, "trophies-community");
    assert!(cx.debug_bounds("trophy-player_one").is_none());
    assert!(cx.debug_bounds("trophy-first_post").is_some());
}

#[gpui::test]
fn many_at_once_are_told_together_and_the_old_code_works_in_the_room(cx: &mut TestAppContext) {
    let (_profile, shell, _, cx) = launcher("trophies-code", Computer::default(), cx);
    shell.update(cx, |shell, cx| {
        shell.trophies.counting = true;
        for deed in [Deed::PlayGame, Deed::Favorite, Deed::Post, Deed::OpenLauncher] {
            shell.achieve(deed, cx);
        }
        shell.navigate(Route::Trophies, cx);
    });
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| {
        assert!(shell.trophies.shown.is_some() && shell.trophies.waiting.is_empty());
    });
    shell.update(cx, |shell, cx| {
        for key in ["up", "up", "up", "down", "down", "left", "right", "left", "right", "b", "a"] {
            shell.trophies_key(key, cx);
        }
        assert!(shell.trophies.record.has(find("thirty_lives").unwrap()));
    });
}
