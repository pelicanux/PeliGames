//! The store page over the catalog that comes with the program: OptiScaler, ANR and Nexus.
use crate::{
    navigation::Route,
    screens::{
        appimage::tests::{Computer, Profile, click, launcher},
        hub::{Action, View},
    },
    state::Shell,
};
use gpui::{
    Entity, KeyUpEvent, Keystroke, Pixels, TestAppContext, VisualTestContext, point, px, size,
};
use peligames_addon_kit::{
    manifest::Target,
    registry::{Installed, InstalledVersion},
    ui::UiContribution,
};
use peligames_desktop::addons::Overview;

/// Window sizes with the usable width that the rail of the sidebar leaves in each.
pub(super) const WIDTHS: [f32; 3] = [1600., 1000., 760.];

pub(super) fn store<'a>(
    name: &str,
    cx: &'a mut TestAppContext,
) -> (Profile, Entity<Shell>, &'a mut VisualTestContext) {
    let (profile, shell, _, cx) = launcher(name, Computer::default(), cx);
    change(&shell, cx, |shell| {
        shell.hub.loaded = true;
        shell.hub.overview = Some(shell.services.addon_overview().unwrap());
        shell.route = Route::AddonHub;
    });
    (profile, shell, cx)
}

pub(super) fn change(shell: &Entity<Shell>, cx: &mut VisualTestContext, act: impl FnOnce(&mut Shell)) {
    shell.update(cx, |shell, cx| {
        act(shell);
        cx.notify();
    });
    cx.run_until_parked();
}

pub(super) fn resize(cx: &mut VisualTestContext, width: f32, height: f32) {
    cx.simulate_resize(size(px(width), px(height)));
    cx.run_until_parked();
}

/// Records `versions` of an add-on of the catalog as installed, with the first one in use.
pub(super) fn install(overview: &mut Overview, id: &str, versions: &[&str]) {
    let entry = overview.entries().into_iter().find(|e| e.manifest.id == id).unwrap();
    let manifest = entry.manifest;
    let versions = versions.iter().map(|version| version.to_string()).collect::<Vec<_>>();
    let settings = manifest
        .contributions
        .iter()
        .find(|contribution| contribution.target == Target::Settings)
        .unwrap();
    overview.contributions.push(UiContribution {
        id: id.into(),
        version: versions[0].clone(),
        name: manifest.name.clone(),
        repository: manifest.repository.clone(),
        category: manifest.category.clone(),
        group: manifest.group.clone(),
        contribution: settings.clone(),
    });
    let selected = Some(versions[0].clone());
    let versions = versions.into_iter().map(|version| {
        let record = InstalledVersion {
            local: false,
            manifest: manifest.clone(),
            archive_sha256: String::new(),
            contents_sha256: String::new(),
            consumers: Default::default(),
        };
        (version, record)
    });
    overview.state.addons.insert(
        id.into(),
        Installed { selected, enabled: true, versions: versions.collect() },
    );
}

fn catalog_version(overview: &Overview, id: &str) -> String {
    let entries = overview.entries();
    entries.iter().find(|e| e.manifest.id == id).unwrap().manifest.version.clone()
}

pub(super) fn install_current(shell: &mut Shell, id: &str) {
    let overview = shell.hub.overview.as_mut().unwrap();
    let version = catalog_version(overview, id);
    install(overview, id, &[&version]);
}

pub(super) fn search(shell: &Entity<Shell>, cx: &mut VisualTestContext, text: &str) {
    shell.update(cx, |shell, cx| {
        shell.hub.search.update(cx, |input, cx| input.set_content(text.into(), cx));
    });
    cx.run_until_parked();
}

pub(super) fn act(shell: &Entity<Shell>, cx: &mut VisualTestContext, action: Action) {
    shell.update(cx, |shell, cx| {
        shell.hub_action(action, cx);
        cx.notify();
    });
    cx.run_until_parked();
}

pub(super) fn enter(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("enter");
    cx.simulate_event(KeyUpEvent { keystroke: Keystroke::parse("enter").unwrap() });
    cx.run_until_parked();
}

#[gpui::test]
fn the_cards_keep_their_size_and_hold_their_pill(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("hub-cards", cx);
    for language in ["pt-BR", "en"] {
        shell.update(cx, |shell, cx| shell.select_language(language, cx));
        for width in WIDTHS {
            resize(cx, width, 1000.);
            let page = cx.debug_bounds("addon-hub-page").unwrap();
            for (card, pill, height) in [
                ("hub-card-optiscaler", "hub-card-action-optiscaler", 196.),
                ("hub-card-anr", "hub-card-action-anr", 196.),
                ("hub-card-nexus", "hub-card-action-nexus", 172.),
            ] {
                let card = cx.debug_bounds(card).unwrap();
                let pill = cx.debug_bounds(pill).unwrap();
                assert_eq!(card.size.height, px(height), "{language} at {width}");
                assert!(card.left() >= page.left() && card.right() <= page.right());
                assert!(
                    pill.left() > card.left()
                        && pill.right() < card.right()
                        && pill.bottom() < card.bottom(),
                    "{language} at {width}: pill {pill:?} card {card:?}"
                );
            }
        }
    }
}

#[gpui::test]
fn the_featured_cards_share_a_row_while_they_fit(cx: &mut TestAppContext) {
    let (_profile, _shell, cx) = store("hub-featured", cx);
    // The rail of the sidebar and the margins take 124 px.
    for (width, side_by_side) in [(1600., true), (760., true), (684., true), (680., false)] {
        resize(cx, width, 1000.);
        let first = cx.debug_bounds("hub-card-optiscaler").unwrap();
        let second = cx.debug_bounds("hub-card-anr").unwrap();
        assert_eq!(first.top() == second.top(), side_by_side, "at {width}");
        assert_eq!(first.size.width, second.size.width);
    }
}

#[gpui::test]
fn the_banner_keeps_its_height_for_every_text(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("hub-banner", cx);
    for language in ["pt-BR", "en"] {
        shell.update(cx, |shell, cx| shell.select_language(language, cx));
        for width in WIDTHS {
            resize(cx, width, 1000.);
            for banner in 0..crate::screens::hub::banners::BANNERS.len() {
                change(&shell, cx, |shell| shell.hub.banner = banner);
                let height = cx.debug_bounds("addon-hub-banner").unwrap().size.height;
                assert_eq!(height, px(160.), "banner {banner} in {language} at {width}");
            }
        }
    }
}

#[gpui::test]
fn a_clicked_banner_goes_on_after_the_mouse_leaves(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("hub-banner-focus", cx);
    let held = |cx: &mut VisualTestContext| {
        let focus = shell.read_with(cx, |shell, _| shell.hub.banner_focus.clone());
        cx.update(|window, cx| focus.contains_focused(window, cx))
    };
    let arrow = cx.debug_bounds("hub-banner-next").unwrap().center();
    cx.simulate_mouse_move(arrow, None, Default::default());
    click(cx, "hub-banner-next");
    assert_eq!(shell.read_with(cx, |shell, _| shell.hub.banner), 1);
    assert!(held(cx));
    cx.simulate_mouse_move(point(px(2.), px(2.)), None, Default::default());
    cx.run_until_parked();
    assert!(!held(cx));
}

#[gpui::test]
fn the_bar_stays_while_the_page_scrolls(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("hub-scroll", cx);
    resize(cx, 960., 640.);
    let places = |cx: &mut VisualTestContext| {
        ["hub-store-bar", "addon-hub-banner"].map(|id| cx.debug_bounds(id).unwrap().top())
    };
    let [bar, banner] = places(cx);
    change(&shell, cx, |shell| shell.hub.scroll.set_offset(point(px(0.), px(-120.))));
    assert_eq!(places(cx), [bar, banner - px(120.)]);
    click(cx, "hub-import");
    let import = cx.debug_bounds("hub-local-pick").unwrap();
    let page = cx.debug_bounds("addon-hub-page").unwrap();
    assert!(import.top() > page.top(), "the import opens where it can be seen");
}

#[gpui::test]
fn any_filter_leaves_only_the_results(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("hub-filters", cx);
    let extras = |cx: &mut VisualTestContext| {
        ["addon-hub-banner", "hub-featured"].map(|id| cx.debug_bounds(id).is_some())
    };
    assert_eq!(extras(cx), [true, true]);
    // The category is looked up in the language of the person.
    search(&shell, cx, " Geração de quadros ");
    assert_eq!(extras(cx), [false, false]);
    assert!(cx.debug_bounds("hub-card-anr").is_some());
    assert!(cx.debug_bounds("hub-card-nexus").is_none());
    let alone = cx.debug_bounds("hub-card-anr").unwrap().size.width;
    assert!(alone < px(420.), "a single result is still a card: {alone:?}");
    search(&shell, cx, "");
    change(&shell, cx, |shell| shell.hub.category = "mods".into());
    assert_eq!(extras(cx), [false, false]);
    change(&shell, cx, |shell| shell.hub.category = "all".into());
    click(cx, "hub-view-installed_filter");
    assert_eq!(extras(cx), [false, false]);
    click(cx, "hub-browse");
    assert_eq!(extras(cx), [true, true]);
}

#[gpui::test]
fn the_featured_section_prefers_what_is_missing_and_does_not_move_after_an_installation(
    cx: &mut TestAppContext,
) {
    let (_profile, shell, cx) = store("hub-chosen", cx);
    let before = cx.debug_bounds("hub-card-anr").unwrap();
    change(&shell, cx, |shell| install_current(shell, "anr"));
    assert_eq!(cx.debug_bounds("hub-card-anr").unwrap(), before);
    // Another visit chooses again.
    change(&shell, cx, |shell| shell.hub.enter());
    let nexus = cx.debug_bounds("hub-card-nexus").unwrap();
    assert_eq!(nexus.top(), cx.debug_bounds("hub-card-optiscaler").unwrap().top());
    change(&shell, cx, |shell| {
        for entry in shell.hub_catalog() {
            install_current(shell, &entry.manifest.id);
        }
        shell.hub.enter();
    });
    assert!(cx.debug_bounds("hub-featured").is_some(), "also with all of them installed");
}

#[gpui::test]
fn the_pill_acts_without_opening_the_details(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("hub-pill", cx);
    change(&shell, cx, |shell| install_current(shell, "nexus"));
    let opened = |cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, _| {
            (shell.hub.configure.clone(), shell.hub.details.selected.clone())
        })
    };
    click(cx, "hub-card-action-nexus");
    assert_eq!(opened(cx), (Some("nexus".into()), None));
    click(cx, "hub-back");
    assert_eq!(opened(cx), (None, None));
    cx.update(|window, cx| {
        let focus = shell.read(cx).hub.focus["hub-card-action-nexus"].clone();
        window.focus(&focus);
    });
    cx.run_until_parked();
    enter(cx);
    assert_eq!(opened(cx), (Some("nexus".into()), None));
    click(cx, "hub-back");
    click(cx, "hub-card-nexus");
    assert_eq!(opened(cx), (None, Some("nexus".into())));
}

#[gpui::test]
fn an_operation_takes_the_place_of_the_pill(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("hub-working", cx);
    change(&shell, cx, |shell| {
        shell.hub.busy = true;
        shell.hub.busy_id = Some("nexus".into());
    });
    assert!(cx.debug_bounds("hub-card-progress-nexus").is_some());
    assert!(cx.debug_bounds("hub-card-action-nexus").is_none());
    assert!(cx.debug_bounds("hub-card-action-anr").is_some());
    click(cx, "hub-card-action-anr");
    shell.read_with(cx, |shell, _| {
        assert!(!shell.hub.fades("nexus") && shell.hub.fades("anr"));
        assert_eq!(shell.hub.busy_id.as_deref(), Some("nexus"));
        assert!(shell.hub.details.selected.is_none());
    });
    // What is asked for meanwhile waits for its turn.
    assert!(cx.debug_bounds("hub-card-job-anr").is_some());
    assert!(cx.debug_bounds("hub-card-action-anr").is_none());
}

#[gpui::test]
fn the_category_menu_opens_and_closes_with_its_control(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("hub-menu", cx);
    let open = |cx: &mut VisualTestContext| cx.debug_bounds("hub-category-menu").is_some();
    click(cx, "hub-categories");
    assert!(open(cx));
    click(cx, "hub-categories");
    assert!(!open(cx));
    // Releasing the key that opened the menu does not choose its first option.
    enter(cx);
    assert!(open(cx));
    cx.simulate_keystrokes("end");
    enter(cx);
    assert!(!open(cx));
    shell.read_with(cx, |shell, _| assert_eq!(shell.hub.category, "captures"));
    click(cx, "hub-categories");
    let page = cx.debug_bounds("addon-hub-page").unwrap();
    cx.simulate_click(page.bottom_left() + point(px(4.), px(-4.)), Default::default());
    cx.run_until_parked();
    assert!(!open(cx), "a press anywhere else closes it");
}

#[gpui::test]
fn an_error_is_shown_out_of_the_scrolled_page(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("hub-errors", cx);
    assert!(cx.debug_bounds("hub-messages").is_none());
    change(&shell, cx, |shell| shell.hub.error = Some("failure".into()));
    let bottom = |bounds: Option<gpui::Bounds<Pixels>>| bounds.unwrap().bottom();
    let messages = cx.debug_bounds("hub-messages");
    let page = cx.debug_bounds("addon-hub-page").unwrap();
    assert!(bottom(messages) <= page.top());
}

#[gpui::test]
fn changing_what_is_listed_returns_to_the_top(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("hub-top", cx);
    resize(cx, 960., 640.);
    for action in [Action::Import, Action::View(View::Installed), Action::Category("mods".into())] {
        change(&shell, cx, |shell| shell.hub.scroll.set_offset(point(px(0.), px(-80.))));
        act(&shell, cx, action);
        assert_eq!(shell.read_with(cx, |shell, _| shell.hub.scroll.offset().y), px(0.));
        change(&shell, cx, |shell| {
            shell.hub.view = View::Explore;
            shell.hub.category = "all".into();
        });
    }
    change(&shell, cx, |shell| shell.hub.scroll.set_offset(point(px(0.), px(-80.))));
    search(&shell, cx, "o");
    assert_eq!(shell.read_with(cx, |shell, _| shell.hub.scroll.offset().y), px(0.));
}

#[gpui::test]
fn the_results_under_the_search_close_when_one_is_chosen(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("hub-results", cx);
    change(&shell, cx, |shell| install_current(shell, "nexus"));
    let listed = |cx: &mut VisualTestContext| cx.debug_bounds("hub-search-results").is_some();
    // The text that found the card does not open the list over the settings.
    search(&shell, cx, "nexus");
    click(cx, "hub-card-action-nexus");
    assert!(cx.debug_bounds("native-addon-panel").is_some() && !listed(cx));
    search(&shell, cx, "opti");
    assert!(listed(cx));
    click(cx, "hub-search-jump-optiscaler");
    assert!(cx.debug_bounds("hub-addon-details").is_some() && !listed(cx));
    // From one page to another, and with the text erased.
    search(&shell, cx, "anr");
    click(cx, "hub-search-jump-anr");
    assert!(!listed(cx));
    search(&shell, cx, "a");
    assert!(listed(cx));
    search(&shell, cx, "");
    assert!(!listed(cx));
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.hub.details.selected.as_deref(), Some("anr"));
    });
}

#[gpui::test]
fn a_menu_does_not_outlive_what_it_was_opened_over(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("hub-menu-left", cx);
    let menu = |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.hub.menu.clone());
    for action in [
        Action::Details("nexus".into()),
        Action::List,
        Action::Configure("nexus".into()),
        Action::Back,
        Action::Guide,
    ] {
        act(&shell, cx, Action::Categories);
        assert!(menu(cx).is_some());
        act(&shell, cx, action);
        assert_eq!(menu(cx), None);
    }
    change(&shell, cx, |shell| shell.hub.guide.hide());
    act(&shell, cx, Action::Categories);
    search(&shell, cx, "nexus");
    assert_eq!(menu(cx), None);
}

#[gpui::test]
fn the_tags_of_a_local_package_fit_a_narrow_card(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("hub-local", cx);
    change(&shell, cx, |shell| {
        install_current(shell, "anr");
        shell.hub.category = "frame-generation".into();
        let addons = &mut shell.hub.overview.as_mut().unwrap().state.addons;
        for version in addons.get_mut("anr").unwrap().versions.values_mut() {
            version.local = true;
        }
    });
    for width in [1600., 960., 760.] {
        resize(cx, width, 640.);
        let card = cx.debug_bounds("hub-card-anr").unwrap();
        let tag = cx.debug_bounds("hub-card-local-anr").unwrap();
        assert!(
            tag.left() > card.left() && tag.right() <= card.right() - px(14.),
            "at {width}: {tag:?} {card:?}"
        );
        // The tags may take a second line, and the row grows with it.
        let pill = cx.debug_bounds("hub-card-action-anr").unwrap();
        assert!(pill.top() > tag.bottom() && pill.bottom() < card.bottom(), "at {width}");
    }
}

#[gpui::test]
fn a_long_text_ends_with_an_ellipsis(cx: &mut TestAppContext) {
    let (_profile, _shell, cx) = store("hub-clamp", cx);
    let clamp = |cx: &mut VisualTestContext, text: &str, lines| {
        cx.update(|_, cx| {
            let normal = gpui::FontWeight::NORMAL;
            crate::widgets::typography::clamp(text, lines, px(100.), px(12.), normal, cx)
        })
    };
    assert_eq!(clamp(cx, "Short", 2), ["Short"]);
    let lines = clamp(cx, "some words and an unbreakablewordthatislong", 2);
    assert_eq!(lines.len(), 2);
    assert!(!lines[0].ends_with(' ') && lines[1].ends_with('…'), "{lines:?}");
    assert!(clamp(cx, "a name that is longer than its card", 1)[0].ends_with('…'));
}
