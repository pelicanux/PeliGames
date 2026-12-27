//! Regression for the narrow labels, unused grid track and unstyled search field.
use super::tests::fixture;
use crate::{
    navigation::{GameTab, Route},
    state::Shell,
};
use gpui::{TestAppContext, px, size};

#[gpui::test]
fn details_layout_keeps_paths_full_width_proton_labels_readable_and_search_styled(
    cx: &mut TestAppContext,
) {
    let (root, host) = fixture("geometry");
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(root.clone());
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
    cx.simulate_resize(size(px(1280.), px(1000.)));
    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        s.route = Route::Game(0);
        cx.notify();
    });
    cx.run_until_parked();
    let dialog = cx.debug_bounds("game-details-dialog").unwrap();
    let cover = cx.debug_bounds("details-cover").unwrap();
    let play = cx.debug_bounds("details-play").unwrap();
    assert!((f32::from(cover.size.width) - 108.).abs() < 1.);
    assert!((f32::from(play.size.width) - 210.).abs() < 1.);
    let last = cx.debug_bounds("details-path-executable").unwrap();
    assert!(
        (f32::from(dialog.right() - last.right()) - 29.).abs() < 3.,
        "unused path track: {dialog:?} {last:?}"
    );
    for width in [1280., 1020., 960.] {
        cx.simulate_resize(size(px(width), px(1000.)));
        view.update(cx, |s, cx| {
            s.tab = GameTab::Options;
            for runner in &mut s.details_runtime.settings.runners {
                runner.name = "Very long Proton version name repeated for regression".repeat(3);
            }
            cx.notify();
        });
        cx.run_until_parked();
        let report = cx
            .debug_bounds("details-report")
            .expect("missing original report toolbar");
        assert_eq!(report.size.height, px(32.));
        let label = cx.debug_bounds("details-proton-label").unwrap();
        let segments = cx.debug_bounds("details-proton-segments").unwrap();
        assert!(
            label.size.width >= px(80.) && label.size.height < px(65.),
            "vertical Proton label: {label:?}"
        );
        assert!(
            segments.left() >= label.right(),
            "controls overlap Proton label"
        );
        assert!(
            segments.right() < px(width),
            "Proton selection escapes window"
        );
    }
    view.update(cx, |s, cx| {
        s.tab = GameTab::Advanced;
        cx.notify();
    });
    cx.run_until_parked();
    let search = cx.debug_bounds("details-advanced-search").unwrap();
    assert_eq!(search.size.height, px(40.));
    assert!(search.size.width >= px(220.) && search.right() <= px(940.));
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert_ne!(
            s.i18n.section("installedSettings", "advancedTitle"),
            "advancedTitle"
        );
        assert_ne!(
            s.i18n
                .section("ui-installed-launch-options", "launch_options"),
            "launch_options"
        );
    });
}

#[gpui::test]
fn pointer_hover_does_not_survive_details_from_recent_or_grid(cx: &mut TestAppContext) {
    use gpui::{Modifiers, point};
    let (root, host) = fixture("hover-return");
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
    cx.simulate_resize(size(px(1280.), px(1000.)));
    cx.update(|w, _| w.activate_window());
    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        s.preferences.reduce_motion = true;
        s.games[0].last_played = 1000;
        s.games[0].minutes = 1;
        cx.notify();
    });
    cx.run_until_parked();
    for selector in ["library-cover-0", "recent-0"] {
        let cover = cx.debug_bounds(selector).unwrap();
        // Avoid play/favorite shortcuts; open details by the artwork's middle.
        cx.simulate_mouse_move(cover.center(), None, Modifiers::default());
        cx.simulate_click(cover.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("game-details-dialog").is_some());
        cx.simulate_mouse_move(point(px(1100.), px(22.)), None, Modifiers::default());
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|w, cx| {
            let s = view.read(cx);
            assert_eq!(s.route, Route::Library);
            assert_eq!(s.library_runtime.hovered, None);
            assert_eq!(s.library_runtime.recent_hovered, None);
            assert!(
                s.library_runtime
                    .recent_hover_anim
                    .values()
                    .all(|v| *v < 0.001)
            );
            assert!(
                s.library_runtime
                    .focus
                    .values()
                    .all(|f| !f.handle.contains_focused(w, cx)),
                "pointer close must not leave keyboard focus highlighting the card"
            );
        });
    }
    // Keyboard navigation restores its focused card, unlike a pointer click.
    cx.simulate_mouse_move(point(px(1100.), px(22.)), None, Modifiers::default());
    let focus = cx.update(|_, cx| {
        view.read(cx)
            .library_runtime
            .focus
            .values()
            .next()
            .unwrap()
            .handle
            .clone()
    });
    cx.update(|w, _| w.focus(&focus));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("game-details-dialog").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.update(|w, _| assert!(focus.is_focused(w)));
    let _ = std::fs::remove_dir_all(root);
}

#[gpui::test]
fn fixed_details_only_scroll_when_content_overflows(cx: &mut TestAppContext) {
    use gpui::point;

    let (root, host) = fixture("content-height");
    let banner = root.join("banner.png");
    image::RgbaImage::from_pixel(1920, 768, image::Rgba([80, 180, 140, 255]))
        .save(&banner)
        .unwrap();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
    cx.simulate_resize(size(px(2055.), px(1228.)));
    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        s.games[0].banner_url = Some(banner.to_string_lossy().into_owned());
        s.route = Route::Game(0);
        cx.notify();
    });
    cx.run_until_parked();
    assert_details_surface_fills_viewport(cx);
    let short = cx.debug_bounds("game-details-dialog").unwrap();
    cx.update(|_, cx| {
        assert!(
            view.read(cx)
                .details_runtime
                .scrollbar
                .scroll
                .max_offset()
                .height
                <= px(1.),
            "short details have a phantom scrollbar"
        )
    });
    let expected_height = (1228_f32 - 90.).min(800_f32.max(1228. * 0.82));
    assert!(
        (f32::from(short.size.height) - expected_height).abs() < 1.,
        "dialog must keep original fixed height: {short:?}"
    );
    view.update(cx, |s, cx| {
        s.tab = GameTab::Options;
        cx.notify();
    });
    cx.run_until_parked();
    assert_details_surface_fills_viewport(cx);
    let long = cx.debug_bounds("game-details-dialog").unwrap();
    let scroll = cx.debug_bounds("game-details-scroll").unwrap();
    assert_eq!(
        long.size.height, short.size.height,
        "changing tabs must not resize the dialog"
    );
    assert!(
        long.size.height <= px(1008.) && scroll.size.height <= px(1006.),
        "long content escapes the dialog limit: {long:?} {scroll:?}"
    );
    // At a short viewport Options really exceeds the available space.
    cx.simulate_resize(size(px(960.), px(720.)));
    cx.run_until_parked();
    assert_details_surface_fills_viewport(cx);
    cx.update(|_, cx| {
        assert!(
            view.read(cx)
                .details_runtime
                .scrollbar
                .scroll
                .max_offset()
                .height
                > px(1.),
            "overflowing options must remain scrollable inside the fixed dialog"
        )
    });
    let surface = cx.debug_bounds("game-details-surface").unwrap();
    let body = cx.debug_bounds("game-details-body").unwrap();
    view.update(cx, |s, cx| {
        let scroll = &s.details_runtime.scrollbar.scroll;
        scroll.set_offset(point(px(0.), -scroll.max_offset().height.min(px(40.))));
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(cx.debug_bounds("game-details-surface").unwrap(), surface);
    assert!(cx.debug_bounds("game-details-body").unwrap().top() < body.top());
    view.update(cx, |s, cx| {
        s.details_runtime.scrollbar.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    });
    let narrow = cx.debug_bounds("game-details-dialog").unwrap();
    assert!((f32::from(narrow.size.height) - 630.).abs() < 1.);
    cx.simulate_resize(size(px(2055.), px(1228.)));
    view.update(cx, |s, cx| {
        s.tab = GameTab::Overview;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(
        cx.debug_bounds("game-details-dialog").unwrap().size.height,
        short.size.height
    );
    cx.update(|_, cx| {
        assert!(
            view.read(cx)
                .details_runtime
                .scrollbar
                .scroll
                .max_offset()
                .height
                <= px(1.),
            "return from a long tab must clear the scrollbar"
        )
    });
    view.update(cx, |s, cx| {
        s.library_runtime.focus_ready = false;
        s.games[0].info.launcher = "Steam".into();
        s.details_runtime.selected = Some(s.games[0].clone());
        s.details_runtime.metadata = Some(Default::default());
        s.details_runtime.metadata.as_mut().unwrap().directory =
            Some(root.join("game").to_string_lossy().into_owned());
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(
            view.read(cx)
                .details_runtime
                .scrollbar
                .scroll
                .max_offset()
                .height
                <= px(1.),
            "Steam overview must not show a scrollbar: {:?} / {:?}",
            view.read(cx).details_runtime.scrollbar.scroll.max_offset(),
            view.read(cx).details_runtime.scrollbar.scroll.bounds()
        )
    });
    for (width, height) in [(2055., 1228.), (1200., 1000.), (960., 720.)] {
        cx.simulate_resize(size(px(width), px(height)));
        cx.run_until_parked();
        assert_details_surface_fills_viewport(cx);
    }
    let portrait = root.join("portrait.png");
    image::RgbaImage::from_pixel(320, 480, image::Rgba([100, 80, 160, 255]))
        .save(&portrait)
        .unwrap();
    view.update(cx, |s, cx| {
        s.games[0].banner_url = None;
        s.games[0].info.cover_url = Some(portrait.to_string_lossy().into_owned());
        cx.notify();
    });
    cx.run_until_parked();
    assert_details_surface_fills_viewport(cx);
    let _ = std::fs::remove_dir_all(root);
}

fn assert_details_surface_fills_viewport(cx: &mut gpui::VisualTestContext) {
    let viewport = cx.debug_bounds("game-details-scroll").unwrap();
    let surface = cx.debug_bounds("game-details-surface").unwrap();
    assert_eq!(surface, viewport, "fixed artwork must fill the scroll viewport");
}

#[gpui::test]
fn spotlight_actions_stay_at_the_right_edge_for_short_and_long_titles(cx: &mut TestAppContext) {
    let (root, host) = fixture("header-actions");
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
    for name in [
        "BLOODSTRIKE",
        "Among Us",
        "The Elder Scrolls V: Skyrim Special Edition",
    ] {
        for width in [1200., 1600., 2055.] {
            cx.simulate_resize(size(px(width), px(1000.)));
            view.update(cx, |s, cx| {
                s.library_runtime.loaded = true;
                s.games[0].info.name = name.into();
                s.route = Route::Game(0);
                cx.notify();
            });
            cx.run_until_parked();
            let header = cx.debug_bounds("game-details-header").unwrap();
            let actions = cx.debug_bounds("details-actions").unwrap();
            let play = cx.debug_bounds("details-play").unwrap();
            assert!(
                (f32::from(header.right() - actions.right()) - 28.).abs() < 1.,
                "actions drift into the center: {name} / {width} / {header:?} / {actions:?}"
            );
            assert!((play.right() - actions.right()).abs() < px(1.));
            let title = cx.debug_bounds("details-title").unwrap();
            let info = cx.debug_bounds("details-info").unwrap();
            let cover = cx.debug_bounds("details-cover").unwrap();
            assert!((info.bottom() - cover.bottom()).abs() <= px(1.));
            assert!(
                title.right() <= actions.left() - px(23.),
                "title overlaps actions"
            );
        }
    }
    let _ = std::fs::remove_dir_all(root);
}

#[gpui::test]
fn play_button_stays_fixed_on_right_for_windows_and_native_linux(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;
    let (root, host) = fixture("linux-vs-win");
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(root.clone());

    let linux_dir = root.join("linux-game");
    std::fs::create_dir_all(&linux_dir).unwrap();
    let linux_bin = linux_dir.join("game.x86_64");
    let mut elf = vec![0u8; 64];
    elf[..4].copy_from_slice(b"\x7fELF");
    elf[4] = 2;
    elf[5] = 1;
    elf[18..20].copy_from_slice(&0x3eu16.to_le_bytes());
    std::fs::write(&linux_bin, elf).unwrap();
    std::fs::set_permissions(&linux_bin, std::fs::Permissions::from_mode(0o755)).unwrap();

    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
    view.update(cx, |s, _cx| {
        let mut steam_linux = s.games[0].clone();
        steam_linux.info.name = "Hollow Knight".into();
        steam_linux.info.launcher = "Steam".into();
        steam_linux.info.path = "steam://rungameid/367520".into();
        steam_linux.directory = Some(linux_dir.to_string_lossy().into_owned());
        steam_linux.executable = Some(linux_bin.to_string_lossy().into_owned());
        steam_linux.prefix = None;
        steam_linux.proton = None;
        steam_linux.platform = Some("native".into());
        s.games.push(steam_linux);

        let mut pel_linux = s.games[0].clone();
        pel_linux.info.name = "Celeste".into();
        pel_linux.info.path = linux_dir.to_string_lossy().into_owned();
        pel_linux.directory = Some(linux_dir.to_string_lossy().into_owned());
        pel_linux.executable = Some(linux_bin.to_string_lossy().into_owned());
        pel_linux.prefix = None;
        pel_linux.proton = None;
        pel_linux.platform = Some("native".into());
        s.games.push(pel_linux);
    });
    for width in [960., 1200., 1280., 1600.] {
        let mut baseline_play = None;
        for (idx, label) in [(0usize, "win"), (1usize, "linux-steam"), (2usize, "linux-pel")] {
            for tab in [
                GameTab::Overview,
                GameTab::Options,
                GameTab::Advanced,
                GameTab::Reset,
            ] {
                for name in [
                    "X",
                    "Hollow Knight",
                    "The Elder Scrolls V: Skyrim Special Edition — Extended Multi Line Title For Testing Height Stability",
                    "SuperLongUnbreakableSingleWordGameTitleWithoutAnySpacesWhatsoever",
                ] {
                    cx.simulate_resize(size(px(width), px(900.)));
                    view.update(cx, |s, cx| {
                        s.library_runtime.loaded = true;
                        s.games[idx].info.name = name.into();
                        s.details_runtime = Default::default();
                        s.tab = tab;
                        s.route = Route::Game(idx);
                        cx.notify();
                    });
                    cx.run_until_parked();
                    let dialog = cx.debug_bounds("game-details-dialog").unwrap();
                    let header = cx.debug_bounds("game-details-header").unwrap();
                    let actions = cx.debug_bounds("details-actions").unwrap();
                    let play = cx.debug_bounds("details-play").unwrap();
                    let title = cx.debug_bounds("details-title").unwrap();
                    assert!(
                        (f32::from(header.right() - actions.right()) - 28.).abs() < 1.,
                        "actions must stay pinned to the right edge ({label}/{tab:?}/{name}/{width}): header={header:?} actions={actions:?}"
                    );
                    assert!(
                        (f32::from(dialog.right() - play.right()) - 29.).abs() < 1.,
                        "play button must stay pinned to the dialog right edge ({label}/{tab:?}/{name}/{width}): dialog={dialog:?} play={play:?}"
                    );
                    assert!((play.right() - actions.right()).abs() < px(1.));
                    assert!(
                        title.right() <= actions.left() - px(19.),
                        "title overlaps actions ({label}/{tab:?}/{name}/{width}): title={title:?} actions={actions:?}"
                    );
                    if let Some(expected) = baseline_play {
                        assert_eq!(
                            play, expected,
                            "play button must stay at fixed coordinates ({label}/{tab:?}/{name}/{width})"
                        );
                    } else {
                        baseline_play = Some(play);
                    }
                }
            }
        }
    }
}

#[gpui::test]
fn nexus_addon_uses_full_modal_and_places_catalog_back_above_header_divider(
    cx: &mut TestAppContext,
) {
    use gpui::Modifiers;
    use peligames_addon_kit::native_ui as ui;

    let (root, host) = fixture("nexus-full-modal");
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(root.clone());

    let mut snapshot = host.addon_overview().unwrap();
    let manifest: peligames_addon_kit::manifest::Manifest =
        serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../addons/nexus/manifest.native.json"
        )))
        .unwrap();
    let version = manifest.version.clone();
    snapshot.state.addons.insert(
        manifest.id.clone(),
        peligames_addon_kit::registry::Installed {
            enabled: true,
            selected: Some(version.clone()),
            versions: std::collections::BTreeMap::from([(
                version,
                peligames_addon_kit::registry::InstalledVersion {
                    local: true,
                    manifest,
                    archive_sha256: String::new(),
                    contents_sha256: String::new(),
                    consumers: Default::default(),
                },
            )]),
        },
    );

    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
    view.update(cx, |s, cx| {
        s.preferences.reduce_motion = true;
        s.library_runtime.loaded = true;
        s.hub.overview = Some(snapshot);
        s.tab = GameTab::Home;
        s.route = Route::Game(0);
        cx.notify();
    });
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1280.), px(1000.)));
    cx.run_until_parked();

    let card = cx.debug_bounds("details-home-addon-nexus").unwrap();
    cx.simulate_click(card.center(), Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(view.read(cx).tab, GameTab::Addon));

    // 1. Regular Nexus Mods tab uses full modal width with no outer panel box or catalog back.
    view.update(cx, |s, cx| {
        let panel = s.details_runtime.addon_panel.as_ref().unwrap().panel.clone();
        panel.update(cx, |p, cx| {
            p.set_test_view(
                ui::View {
                    title: "Nexus Mods".into(),
                    notice: None,
                    refresh_ms: None,
                    subpage: None,
                    select_category: None,
                    categories: vec![ui::Category {
                        id: "mods".into(),
                        label: "Mods".into(),
                        hint: String::new(),
                        hide_header: true,
                        enabled: true,
                        icon: "mods".into(),
                        sections: vec![ui::Section {
                            title: String::new(),
                            columns: false,
                            controls: vec![ui::Control::EmptyState {
                                title: "Nenhum mod instalado".into(),
                                subtitle: "Procure no catálogo do Nexus.".into(),
                                actions: Vec::new(),
                            }],
                        }],
                    }],
                },
                "mods".into(),
            );
            cx.notify();
        });
        cx.notify();
    });
    cx.run_until_parked();
    let surface = cx.debug_bounds("game-details-surface").unwrap();
    let panel_bounds = cx.debug_bounds("native-addon-panel").unwrap();
    let cover = cx.debug_bounds("details-cover").unwrap();
    let header = cx.debug_bounds("game-details-header").unwrap();
    let info = cx.debug_bounds("details-info").unwrap();
    let close = cx.debug_bounds("game-details-close").unwrap();
    let play = cx.debug_bounds("details-play").unwrap();
    let tabs = cx.debug_bounds("game-details-tabs").unwrap();
    let body = cx.debug_bounds("game-details-body").unwrap();
    assert!((panel_bounds.left() - surface.left()).abs() <= px(2.));
    assert!((panel_bounds.right() - surface.right()).abs() <= px(2.));
    assert!((f32::from(cover.size.width) - 108.).abs() < 1.);
    assert!((f32::from(cover.size.height) - 162.).abs() < 1.);
    assert!(
        header.size.height < px(210.),
        "compact header should free vertical space for mods: header={header:?}"
    );
    assert!(
        (info.bottom() - cover.bottom()).abs() <= px(1.),
        "game information must align with the bottom of the cover: info={info:?} cover={cover:?}"
    );
    assert!(
        play.top() >= close.bottom() + px(4.),
        "play button must stay clear below close button: play={play:?} close={close:?}"
    );
    assert!((body.top() - tabs.bottom()).abs() <= px(2.));
    assert!((surface.bottom() - body.bottom()).abs() <= px(2.));
    assert!(cx.debug_bounds("game-details-catalog-back").is_none());

    // 2. Fullscreen Catalog promotes Back button above header divider and fills lower modal.
    view.update(cx, |s, cx| {
        let panel = s.details_runtime.addon_panel.as_ref().unwrap().panel.clone();
        panel.update(cx, |p, cx| {
            p.set_test_view(
                ui::View {
                    title: "Nexus Mods".into(),
                    notice: None,
                    refresh_ms: None,
                    select_category: None,
                    subpage: Some(ui::Subpage {
                        title: "Catálogo Nexus".into(),
                        subtitle: "Jogo · Catálogo".into(),
                        breadcrumbs: vec![ui::Choice {
                            value: String::new(),
                            label: "Catálogo Nexus".into(),
                        }],
                        back_id: "catalog.close".into(),
                        back_label: "Voltar ao jogo".into(),
                        fullscreen: true,
                        sections: vec![ui::Section {
                            title: String::new(),
                            columns: false,
                            controls: vec![ui::Control::Text {
                                label: "Catálogo".into(),
                                text: "Conteúdo".into(),
                            }],
                        }],
                    }),
                    categories: Vec::new(),
                },
                "mods".into(),
            );
            cx.notify();
        });
        s.details_runtime.addon_fullscreen = true;
        cx.notify();
    });
    cx.run_until_parked();

    let header = cx.debug_bounds("game-details-header").unwrap();
    let browsing_cover = cx.debug_bounds("details-cover").unwrap();
    assert!((f32::from(browsing_cover.size.width) - 52.).abs() < 1.);
    let catalog = cx.debug_bounds("game-details-catalog").unwrap();
    let scroll = cx.debug_bounds("game-details-scroll").unwrap();
    let body = cx.debug_bounds("game-details-body").unwrap();
    let surface = cx.debug_bounds("game-details-surface").unwrap();
    let back = cx.debug_bounds("game-details-catalog-back").unwrap();
    assert!(
        back.bottom() <= catalog.top() && back.bottom() <= body.top(),
        "back button must sit above the header divider: back={back:?} catalog={catalog:?} body={body:?}"
    );
    assert!(
        back.top() >= header.top() && back.bottom() <= header.bottom(),
        "back button must sit inside header bounds: back={back:?} header={header:?}"
    );
    assert!(cx.debug_bounds("native-subpage-back-catalog.close").is_none());
    assert!((body.left() - surface.left()).abs() <= px(2.));
    assert!((body.right() - surface.right()).abs() <= px(2.));
    assert!((catalog.left() - surface.left()).abs() <= px(2.));
    assert!((catalog.right() - surface.right()).abs() <= px(2.));
    assert!(
        (surface.bottom() - catalog.bottom()).abs() <= px(2.),
        "fullscreen catalog container must reach bottom of dialog surface: catalog={catalog:?} surface={surface:?}"
    );
    assert!((scroll.left() - surface.left()).abs() <= px(2.));
    assert!((scroll.right() - surface.right()).abs() <= px(2.));
    assert!(
        (surface.bottom() - scroll.bottom()).abs() <= px(2.),
        "fullscreen catalog scroll viewport must reach bottom of dialog surface: scroll={scroll:?} surface={surface:?}"
    );
    cx.update(|_, cx| {
        let max_y = view
            .read(cx)
            .details_runtime
            .scrollbar
            .scroll
            .max_offset()
            .height;
        assert!(
            max_y <= px(1.),
            "short catalog should not overflow scroll viewport: max_y={max_y:?}"
        );
    });
}

#[gpui::test]
fn options_lives_inside_home_with_addon_style_sidebar_and_advanced_category(
    cx: &mut TestAppContext,
) {
    use gpui::Modifiers;

    let (root, host) = fixture("options-in-home-sidebar");
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(root.clone());

    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
    view.update(cx, |s, cx| {
        s.preferences.reduce_motion = true;
        s.library_runtime.loaded = true;
        cx.notify();
    });
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1280.), px(900.)));
    cx.run_until_parked();

    let cover = cx.debug_bounds("library-cover-0").unwrap();
    cx.simulate_click(cover.center(), Modifiers::default());
    cx.run_until_parked();

    let addons_btn = cx.debug_bounds("details-home-Addons").unwrap();
    let overview_btn = cx.debug_bounds("details-home-Overview").unwrap();
    let options_btn = cx.debug_bounds("details-home-Options").unwrap();
    let reset_btn = cx.debug_bounds("details-home-Reset").unwrap();
    assert!(cx.debug_bounds("details-home-Advanced").is_none());
    assert!(addons_btn.right() <= overview_btn.left() + px(1.));
    assert!(overview_btn.right() <= options_btn.left() + px(1.));
    assert!(options_btn.right() <= reset_btn.left() + px(1.));

    // Check blurred full-height lower modal surface across Home sections.
    for section_selector in [
        "details-home-Addons",
        "details-home-Overview",
        "details-home-Reset",
        "details-home-Options",
    ] {
        let btn = cx.debug_bounds(section_selector).unwrap();
        cx.simulate_click(btn.center(), Modifiers::default());
        cx.run_until_parked();
        let surface = cx.debug_bounds("game-details-surface").unwrap();
        let tabs = cx.debug_bounds("game-details-tabs").unwrap();
        let body = cx.debug_bounds("game-details-body").unwrap();
        assert!(
            (body.top() - tabs.bottom()).abs() <= px(2.),
            "{section_selector}: body must start at tabs divider: body={body:?} tabs={tabs:?}"
        );
        assert!(
            body.bottom() >= surface.bottom() - px(2.),
            "{section_selector}: blurred body must stretch to modal bottom: body={body:?} surface={surface:?}"
        );
        cx.update(|_, cx| {
            let s = view.read(cx);
            assert_eq!(s.tab, GameTab::Home);
            assert_eq!(s.details_runtime.workspace.opened.len(), 1);
        });
    }

    // Options already stays selected inside Home after the section loop above; inspect add-on style sidebar + Advanced category.
    let surface = cx.debug_bounds("game-details-surface").unwrap();
    let sidebar = cx.debug_bounds("options-sidebar").unwrap();
    let content = cx.debug_bounds("options-content").unwrap();
    assert!((sidebar.left() - surface.left()).abs() <= px(2.));
    assert!((content.right() - surface.right()).abs() <= px(2.));
    assert!(sidebar.right() <= content.left() + px(1.));

    for selector in [
        "options-category-execution",
        "options-category-game",
        "options-category-maintenance",
        "options-category-advanced",
    ] {
        assert!(
            cx.debug_bounds(selector).is_some(),
            "missing options sidebar category {selector}"
        );
    }

    // Default Execution category places Steam-style launch & DLL bars inline to the right of the labels.
    let launch_bar = cx.debug_bounds("opts-launch-input-bar").unwrap();
    let dll_bar = cx.debug_bounds("opts-dll-input-bar").unwrap();
    assert!(launch_bar.left() > content.left() + px(120.));
    assert!(dll_bar.left() > content.left() + px(120.));

    // Selecting Game switches in place inside Home -> Options.
    let game_cat = cx.debug_bounds("options-category-game").unwrap();
    cx.simulate_click(game_cat.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("opts-save-name").is_none());
    for selector in [
        "opts-name-input-bar",
        "opts-prefix-input-bar",
        "opts-choose-prefix",
        "opts-executable-input-bar",
        "opts-browse-exe",
        "opts-choose-exe",
        "opts-run-prefix-program",
        "opts-toggle-prefix-programs",
    ] {
        assert!(
            cx.debug_bounds(selector).is_some(),
            "missing Game config element {selector}"
        );
    }

    // Selecting Maintenance switches in place inside Home -> Options.
    let maint_cat = cx.debug_bounds("options-category-maintenance").unwrap();
    cx.simulate_click(maint_cat.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("opts-tool-winecfg").is_some());
    assert!(cx.debug_bounds("opts-run-prefix-program").is_some());
    assert!(cx.debug_bounds("opts-toggle-prefix-programs").is_some());

    // Selecting Advanced switches to Advanced settings inside Options and stays inside Home.
    let adv_cat = cx.debug_bounds("options-category-advanced").unwrap();
    cx.simulate_click(adv_cat.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("details-advanced-search").is_some());
    assert!(cx.debug_bounds("adv-group-hardware").is_some());
    assert!(cx.debug_bounds("game-tab-Advanced").is_none());
    assert!(cx.debug_bounds("game-tab-Options").is_none());
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert_eq!(s.tab, GameTab::Home);
        assert_eq!(s.details_runtime.workspace.opened.len(), 1);
    });

}

#[gpui::test]
fn returning_to_addon_tab_restores_fullscreen_catalog_and_leaving_hub_clears_panel(
    cx: &mut TestAppContext,
) {
    use gpui::Modifiers;

    let (root, host) = fixture("addon-tab-restore-and-hub-leave");
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(root.clone());

    let mut snapshot = host.addon_overview().unwrap();
    let manifest: peligames_addon_kit::manifest::Manifest =
        serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../addons/nexus/manifest.native.json"
        )))
        .unwrap();
    let version = manifest.version.clone();
    snapshot.state.addons.insert(
        manifest.id.clone(),
        peligames_addon_kit::registry::Installed {
            enabled: true,
            selected: Some(version.clone()),
            versions: std::collections::BTreeMap::from([(
                version,
                peligames_addon_kit::registry::InstalledVersion {
                    local: true,
                    manifest,
                    archive_sha256: String::new(),
                    contents_sha256: String::new(),
                    consumers: Default::default(),
                },
            )]),
        },
    );

    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
    view.update(cx, |s, cx| {
        s.preferences.reduce_motion = true;
        s.library_runtime.loaded = true;
        s.hub.loaded = true;
        s.hub.overview = Some(snapshot);
        s.route = Route::AddonHub;
        s.hub.configure = Some("nexus".into());
        cx.notify();
    });
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1280.), px(960.)));
    cx.run_until_parked();

    cx.update(|_, cx| {
        let s = view.read(cx);
        assert!(s.hub.native_panel.is_some(), "hub configure should mount native panel");
    });

    // Changing the language of the launcher reaches the open panel without closing it.
    let mounted = view.read_with(cx, |s, _| s.hub.native_panel.clone().unwrap().1);
    let other = view.read_with(cx, |s, cx| {
        if mounted.read(cx).language().starts_with("pt") { "en" } else { "pt-BR" }
    });
    view.update(cx, |s, cx| {
        s.preferences.language = other.into();
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let panel = &view.read(cx).hub.native_panel.as_ref().unwrap().1;
        assert_eq!(panel, &mounted, "the open panel is kept");
        assert_eq!(panel.read(cx).language(), other);
    });

    // Leaving AddonHub must drop the mounted Hub Settings panel so it cannot poll in background.
    view.update(cx, |s, cx| s.navigate(Route::Library, cx));
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert!(s.hub.native_panel.is_none());
        assert!(s.hub.configure.is_none());
    });

    // Open game details and enter Nexus Mods tab, then put its Panel in fullscreen Catalog state.
    let cover = cx.debug_bounds("library-cover-0").unwrap();
    cx.simulate_click(cover.center(), Modifiers::default());
    cx.run_until_parked();
    let card = cx.debug_bounds("details-home-addon-nexus").unwrap();
    cx.simulate_click(card.center(), Modifiers::default());
    cx.run_until_parked();

    view.update(cx, |s, cx| {
        let panel = s.details_runtime.addon_panel.as_ref().unwrap().panel.clone();
        panel.update(cx, |p, cx| {
            p.set_test_view(
                peligames_addon_kit::native_ui::View {
                    title: "Nexus Mods".into(),
                    notice: None,
                    refresh_ms: None,
                    select_category: None,
                    subpage: Some(peligames_addon_kit::native_ui::Subpage {
                        title: "Catálogo Nexus".into(),
                        subtitle: "Jogo · Catálogo".into(),
                        breadcrumbs: Vec::new(),
                        back_id: "catalog.close".into(),
                        back_label: "Voltar ao jogo".into(),
                        fullscreen: true,
                        sections: Vec::new(),
                    }),
                    categories: Vec::new(),
                },
                "mods".into(),
            );
            cx.notify();
        });
        s.details_runtime.addon_fullscreen = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("game-details-catalog").is_some());
    assert!(cx.debug_bounds("game-details-catalog-back").is_some());

    // Switch to Home and verify fullscreen flag clears cleanly.
    view.update(cx, |s, cx| {
        s.select_detail_tab(super::workspace::Tab::Core(GameTab::Home), cx);
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("details-home").is_some());
    cx.update(|_, cx| assert!(!view.read(cx).details_runtime.addon_fullscreen));

    // Switch back to Nexus Mods and verify fullscreen Catalog + Back button are restored.
    view.update(cx, |s, cx| {
        s.select_detail_tab(super::workspace::Tab::Addon("nexus".into()), cx);
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert_eq!(s.tab, GameTab::Addon);
        assert!(s.details_runtime.addon_fullscreen);
    });
    assert!(cx.debug_bounds("game-details-catalog").is_some());
    assert!(cx.debug_bounds("game-details-catalog-back").is_some());
}

#[gpui::test]
fn addon_nav_request_switches_from_library_and_other_game_to_target_addon_tab(
    cx: &mut TestAppContext,
) {
    let (root, host) = fixture("addon-deep-link-nav");
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(root.clone());

    let game_b_dir = root.join("GameB");
    std::fs::create_dir_all(&game_b_dir).unwrap();
    let game_b: peligames_desktop::library::LibraryGame = serde_json::from_value(serde_json::json!({
        "info": {
            "name": "Game B",
            "path": game_b_dir.join("GameB.exe").to_string_lossy(),
            "app_id": null,
            "cover_url": null,
            "launcher": "PeliGames"
        },
        "directory": game_b_dir.to_string_lossy()
    }))
    .expect("library game fixture");

    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        s.games.push(game_b);
        cx.notify();
    });
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1280.), px(960.)));
    cx.run_until_parked();

    // An incoming download opens over the settings page and returns to it on close.
    cx.update(|window, cx| view.update(cx, |s, cx| {
        s.route = Route::Settings;
        s.handle_addon_nav_request(
            crate::addon_nav::AddonNavRequest {
                addon_id: "nexus".into(),
                game_directory: Some(game_b_dir.to_string_lossy().into_owned()),
                game_id: None,
                category: Some("downloads".into()),
            },
            None,
            cx,
        );
        assert_eq!(s.route, Route::Game(1));
        assert_eq!(s.tab, GameTab::Addon);
        assert_eq!(
            s.details_runtime.workspace.addon.as_deref(),
            Some("nexus")
        );
        assert_eq!(
            s.details_runtime.pending_addon_nav,
            Some(("nexus".into(), Some("downloads".into())))
        );
        assert_eq!(s.details_runtime.background_route, Some(Route::Settings));
        s.close_game_details(window, cx);
        assert_eq!(s.route, Route::Settings);
    }));

    // Switch to Game A, then route back to Game B via game_id.
    view.update(cx, |s, cx| {
        s.route = Route::Game(0);
        s.details_runtime = super::State::for_game(Some(s.games[0].clone()));
        s.tab = GameTab::Home;
        let game_b_id = s.games[1].id().to_string();
        s.handle_addon_nav_request(
            crate::addon_nav::AddonNavRequest {
                addon_id: "nexus".into(),
                game_directory: None,
                game_id: Some(game_b_id),
                category: Some("downloads".into()),
            },
            None,
            cx,
        );
        assert_eq!(s.route, Route::Game(1));
        assert_eq!(s.tab, GameTab::Addon);
        assert_eq!(
            s.details_runtime.pending_addon_nav,
            Some(("nexus".into(), Some("downloads".into())))
        );
    });
}
