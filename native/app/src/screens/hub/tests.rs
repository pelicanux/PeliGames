//! The Hub in a window: the panel of an add-on here, the store in its own module.
mod guide;
mod installed;
mod store;
mod updates;

use crate::{navigation::Route, state::Shell};
use gpui::{TestAppContext, px, size};
use peligames_addon_kit::native_ui::{Category, Control, Section, View};

fn button(id: &str, label: &str) -> Control {
    Control::LabeledButton {
        id: id.into(),
        label: label.into(),
        icon: String::new(),
        enabled: true,
        danger: false,
        quiet: false,
        stretch: false,
        confirmation: None,
    }
}

fn category(id: &str, sections: Vec<Vec<Control>>) -> Category {
    Category {
        id: id.into(),
        label: id.into(),
        hint: String::new(),
        hide_header: true,
        enabled: true,
        icon: "settings".into(),
        sections: sections
            .into_iter()
            .map(|controls| Section { title: String::new(), columns: false, controls })
            .collect(),
    }
}

/// A heading with an action above a note that wraps is enough for GPUI to reuse the height of text
/// measured at zero width, which left the menu taller than the card around it.
fn view() -> View {
    View {
        title: "Example".into(),
        notice: None,
        refresh_ms: None,
        subpage: None,
        select_category: None,
        categories: vec![
            category(
                "setup",
                vec![
                    vec![
                        Control::IconHeading {
                            icon: "sliders".into(),
                            title: "Configuração inicial".into(),
                            subtitle: String::new(),
                            actions: vec![button("close", "Voltar")],
                        },
                        Control::AccentNote {
                            icon: String::new(),
                            text: "Texto explicativo longo o bastante para quebrar em mais de uma linha. "
                                .repeat(3),
                        },
                    ],
                    vec![button("last", "Continuar")],
                ],
            ),
            category("support", Vec::new()),
        ],
    }
}

#[gpui::test]
fn addon_menu_and_sections_stay_inside_the_panel_card(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!("peligames-hub-panel-{}", std::process::id()));
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let _cleanup = Cleanup(root.clone());
    let host = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
    let overview = host.addon_overview().unwrap();

    let (shell, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
    shell.update(cx, |s, cx| {
        s.preferences.reduce_motion = true;
        s.library_runtime.loaded = true;
        s.hub.loaded = true;
        s.hub.overview = Some(overview);
        s.route = Route::AddonHub;
        s.hub.configure = Some("example".into());
        cx.notify();
    });
    cx.run_until_parked();
    let panel = shell.update(cx, |s, _| s.hub.native_panel.as_ref().unwrap().1.clone());

    for width in [700., 1000., 1126., 1250., 1400., 1700.] {
        cx.simulate_resize(size(px(width), px(734.)));
        panel.update(cx, |p, cx| {
            p.set_test_view(view(), "setup".into());
            cx.notify();
        });
        cx.run_until_parked();
        let card = cx.debug_bounds("native-addon-panel").unwrap();
        // The divider is pinned to the top and bottom of the menu, so these are its ends too.
        let menu = cx.debug_bounds("native-addon-navigation").unwrap();
        let last = cx.debug_bounds("native-action-last").unwrap();
        assert!(
            (menu.top() - card.top() - px(1.)).abs() <= px(1.)
                && (card.bottom() - menu.bottom() - px(1.)).abs() <= px(1.),
            "menu must span exactly the card at {width}: menu={menu:?} card={card:?}"
        );
        assert!(
            last.bottom() < card.bottom(),
            "sections must stay inside the card at {width}: last={last:?} card={card:?}"
        );
    }
}
