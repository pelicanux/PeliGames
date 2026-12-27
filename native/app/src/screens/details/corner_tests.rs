//! Regression for square layers showing outside the rounded corners of the window and its dialogs.
use super::tests::fixture;
use crate::{
    navigation::{GameTab, Route},
    state::Shell,
};
use gpui::{
    Bounds, Entity, Modifiers, Pixels, Point, TestAppContext, VisualTestContext, point, px, size,
};
use peligames_addon_kit::native_ui as ui;
use std::collections::BTreeMap;

struct Cleanup(std::path::PathBuf);
impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Points this far from both edges are outside every radius used by windows and dialogs.
fn corners(bounds: Bounds<Pixels>, inset: f32) -> [Point<Pixels>; 4] {
    let inset = px(inset);
    [
        bounds.origin + point(inset, inset),
        point(bounds.right() - inset, bounds.top() + inset),
        point(bounds.left() + inset, bounds.bottom() - inset),
        point(bounds.right() - inset, bounds.bottom() - inset),
    ]
}

fn assert_window_corners_are_empty(layer: &str, cx: &mut VisualTestContext) {
    let viewport = cx.update(|window, _| window.viewport_size());
    for corner in corners(Bounds::new(point(px(0.), px(0.)), viewport), 2.) {
        let painted = cx.painted_at(corner);
        assert!(
            painted.is_empty(),
            "{layer} leaks at {corner:?}: {painted:?}"
        );
    }
    let edge = point(viewport.width / 2., viewport.height - px(3.));
    assert!(
        !cx.painted_at(edge).is_empty(),
        "nothing painted at the bottom edge"
    );
}

fn set(view: &Entity<Shell>, cx: &mut VisualTestContext, change: impl FnOnce(&mut Shell)) {
    view.update(cx, |shell, cx| {
        change(shell);
        cx.notify();
    });
    cx.run_until_parked();
}

#[gpui::test]
fn window_corners_stay_empty_under_every_kind_of_layer(cx: &mut TestAppContext) {
    let (root, host) = fixture("window-corners");
    let _cleanup = Cleanup(root.clone());
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
    cx.simulate_resize(size(px(1280.), px(1000.)));
    set(&view, cx, |s| {
        s.preferences.reduce_motion = true;
        s.library_runtime.loaded = true;
    });
    assert_window_corners_are_empty("library", cx);

    // Covers the window below the title bar.
    set(&view, cx, |s| s.route = Route::Game(0));
    assert!(cx.debug_bounds("game-details-overlay").is_some());
    assert_window_corners_are_empty("game details", cx);
    set(&view, cx, |s| s.route = Route::Library);

    set(&view, cx, |s| {
        s.chrome_ui.modal = Some(crate::screens::chrome::Modal::Credits)
    });
    assert_window_corners_are_empty("launcher dialog", cx);
    set(&view, cx, |s| s.chrome_ui.modal = None);

    // Covers the whole window, title bar included.
    set(&view, cx, |s| s.maintenance.reset_open = true);
    assert!(cx.debug_bounds("maintenance-confirmation").is_some());
    assert_window_corners_are_empty("maintenance confirmation", cx);
}

#[gpui::test]
fn log_window_corners_stay_empty_with_its_header_and_delete_prompt(cx: &mut TestAppContext) {
    let (root, host) = fixture("log-corners");
    let _cleanup = Cleanup(root.clone());
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
    cx.run_until_parked();
    cx.update(|window, cx| {
        view.update(cx, |s, cx| {
            let game = s.games[0].clone();
            s.open_game_logs(&game, window, cx);
        })
    });
    let logs = view.update(cx, |s, _| {
        *s.library_runtime.log_windows.values().next().unwrap()
    });
    let cx = &mut VisualTestContext::from_window(logs.into(), cx);
    cx.run_until_parked();
    assert_window_corners_are_empty("logs", cx);
    logs.update(cx, |s, _, cx| {
        s.confirm_delete = true;
        cx.notify();
    })
    .unwrap();
    cx.run_until_parked();
    assert_window_corners_are_empty("logs delete prompt", cx);
}

#[gpui::test]
fn dialog_corners_show_only_what_is_behind_the_dialog(cx: &mut TestAppContext) {
    let (root, host) = fixture("dialog-corners");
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
            versions: BTreeMap::from([(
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
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1280.), px(1000.)));
    set(&view, cx, |s| {
        s.preferences.reduce_motion = true;
        s.library_runtime.loaded = true;
        s.hub.overview = Some(snapshot);
        s.tab = GameTab::Home;
        s.route = Route::Game(0);
    });
    let dialog = cx.debug_bounds("game-details-dialog").unwrap();
    let home = around_corners(dialog, cx);

    let card = cx.debug_bounds("details-home-addon-nexus").unwrap();
    cx.simulate_click(card.center(), Modifiers::default());
    cx.run_until_parked();
    view.update(cx, |s, cx| {
        let panel = s
            .details_runtime
            .addon_panel
            .as_ref()
            .unwrap()
            .panel
            .clone();
        panel.update(cx, |p, cx| {
            p.set_test_view(page_with_footer(), "mods".into());
            cx.notify();
        });
        s.details_runtime.addon_fullscreen = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(cx.debug_bounds("game-details-dialog"), Some(dialog));
    let footer = cx.debug_bounds("native-addon-page-footer").unwrap();
    assert!(
        (dialog.bottom() - footer.bottom()).abs() <= px(2.),
        "the footer must touch the dialog edge for this test to mean anything"
    );
    let page = around_corners(dialog, cx);

    // Both points gain the dimming layer and the shadow; the dialog adds nothing of its own.
    set(&view, cx, |s| s.route = Route::Library);
    assert!(cx.debug_bounds("game-details-dialog").is_none());
    let library = around_corners(dialog, cx);
    for (content, open) in [("home", home), ("add-on page with footer", page)] {
        for (corner, (open, closed)) in open.iter().zip(&library).enumerate() {
            let [inside, outside] = [0, 1].map(|side| added(&open[side], &closed[side]));
            assert_eq!(inside, outside, "{content} leaks at corner {corner}");
        }
    }
}

fn page_with_footer() -> ui::View {
    ui::View {
        title: "Nexus Mods".into(),
        notice: None,
        refresh_ms: None,
        select_category: None,
        subpage: Some(ui::Subpage {
            title: "Mod".into(),
            subtitle: String::new(),
            breadcrumbs: Vec::new(),
            back_id: "catalog.close".into(),
            back_label: "Voltar ao jogo".into(),
            fullscreen: true,
            sections: vec![ui::Section {
                title: String::new(),
                columns: false,
                controls: vec![ui::Control::PageFooter {
                    actions: vec![ui::Control::Button {
                        id: "install".into(),
                        label: "Instalar".into(),
                        enabled: true,
                        danger: false,
                        confirmation: None,
                    }],
                }],
            }],
        }),
        categories: Vec::new(),
    }
}

/// How many primitives of each kind cover the points just inside and just outside every corner of
/// the dialog rectangle. Both are outside its arc.
fn around_corners(dialog: Bounds<Pixels>, cx: &mut VisualTestContext) -> Vec<[Painted; 2]> {
    corners(dialog, 3.)
        .into_iter()
        .zip(corners(dialog, -3.))
        .map(|(inside, outside)| [inside, outside].map(|at| count(cx.painted_at(at))))
        .collect()
}

type Painted = BTreeMap<&'static str, i32>;

fn count(names: Vec<&'static str>) -> Painted {
    let mut painted = Painted::new();
    for name in names {
        *painted.entry(name).or_default() += 1;
    }
    painted
}

fn added(open: &Painted, closed: &Painted) -> Painted {
    let mut added = open.clone();
    for (name, amount) in closed {
        *added.entry(name).or_default() -= amount;
    }
    added.retain(|_, amount| *amount != 0);
    added
}
