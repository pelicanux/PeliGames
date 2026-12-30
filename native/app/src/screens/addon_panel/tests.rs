use super::{Action, Control, DesktopServices, Panel, View, ui};
use gpui::{
    AppContext, Context, Focusable, InteractiveElement, Modifiers, Styled, TestAppContext, point, px, size,
};
mod components;
mod panes;

fn fixture(cx: &mut Context<Panel>) -> (std::path::PathBuf, Panel) {
    let root =
        std::env::temp_dir().join(format!("peligames-native-addon-ui-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let host = DesktopServices::open(root.join("profile")).unwrap();
    let mut p = Panel::unloaded(
        host,
        "example".into(),
        peligames_addon_kit::manifest::Target::GameMods,
        "game".into(),
        ui::Context {
            language: "pt-BR".into(),
            ..Default::default()
        },
        cx,
    );
    p.category = "main".into();
    p.view = Some(View {
        title: "Example".into(),
        notice: None,
        refresh_ms: None,
        subpage: None,
        select_category: None,
        categories: vec![ui::Category {
            id: "main".into(),
            label: "Menu e compatibilidade".into(),
            hint: String::new(),
            hide_header: false,
            enabled: true,
            icon: "settings".into(),
            sections: vec![ui::Section {
                title: "Menu".into(),
                columns: true,
                controls: vec![
                    Control::Select {
                        id: "scale".into(),
                        label: "Escala".into(),
                        value: "1".into(),
                        choices: vec![ui::Choice {
                            value: "1".into(),
                            label: "100%".into(),
                        }],
                        enabled: true,
                    },
                    Control::Shortcut {
                        id: "key".into(),
                        label: "Tecla do menu".into(),
                        value: "0x2D".into(),
                        enabled: true,
                    },
                ],
            }],
        }],
    }.into());
    (root, p)
}
#[gpui::test]
fn columns_match_the_original_and_dropdown_does_not_grow_the_layout(cx: &mut TestAppContext) {
    let mut root = None;
    let (_view, cx) = cx.add_window_view(|_, cx| {
        let (r, p) = fixture(cx);
        root = Some(r);
        p
    });
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1000.), px(700.)));
    cx.run_until_parked();
    let scale = cx.debug_bounds("native-select-scale").unwrap();
    let key = cx.debug_bounds("native-key-key").unwrap();
    assert!(scale.size.width <= px(321.));
    let panel_before = cx.debug_bounds("native-addon-panel").unwrap();
    cx.simulate_click(scale.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("native-dropdown").is_some());
    let panel_after = cx.debug_bounds("native-addon-panel").unwrap();
    assert_eq!(panel_before.size, panel_after.size);
    assert!(key.left() > scale.right());
    cx.simulate_resize(size(px(600.), px(700.)));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("native-key-key").unwrap().top()
            > cx.debug_bounds("native-select-scale").unwrap().bottom()
    );
    std::fs::remove_dir_all(root.unwrap()).unwrap();
}
#[gpui::test]
fn page_size_select_is_as_wide_as_its_label_and_so_is_its_menu(cx: &mut TestAppContext) {
    let mut root = None;
    let (_view, cx) = cx.add_window_view(|_, cx| {
        let (r, mut p) = fixture(cx);
        root = Some(r);
        let mut view = (**p.view.as_ref().unwrap()).clone();
        view.categories[0].sections[0].controls = vec![Control::Pagination {
            page: 1,
            total_pages: 3,
            prev_id: "page_prev".into(),
            next_id: "page_next".into(),
            page_size_id: Some("page_size".into()),
            page_size: Some("20".into()),
            page_sizes: [20, 30, 40, 50]
                .map(|n| ui::Choice {
                    value: n.to_string(),
                    label: format!("{n} por página"),
                })
                .into(),
            enabled: true,
        }];
        p.view = Some(view.into());
        p
    });
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1000.), px(700.)));
    cx.run_until_parked();
    let select = cx.debug_bounds("native-select-page_size").unwrap();
    assert!(
        select.size.width > px(60.) && select.size.width < px(180.),
        "the page size select must hug its label: {select:?}"
    );
    cx.simulate_click(select.center(), Modifiers::default());
    cx.run_until_parked();
    let menu = cx.debug_bounds("native-dropdown").unwrap();
    assert!(
        menu.size.width >= select.size.width && menu.size.width < px(240.),
        "the page size menu must stay compact: {menu:?} for {select:?}"
    );
    std::fs::remove_dir_all(root.unwrap()).unwrap();
}
#[gpui::test]
fn a_hero_carrying_the_page_title_replaces_the_text_header(cx: &mut TestAppContext) {
    fn with_page(panel: &mut Panel, hero_title: &str) {
        let mut view = (**panel.view.as_ref().unwrap()).clone();
        view.subpage = Some(ui::Subpage {
            title: "Lazy Builder".into(),
            subtitle: "Palworld".into(),
            breadcrumbs: Vec::new(),
            back_id: "back".into(),
            back_label: "Voltar".into(),
            fullscreen: true,
            sections: vec![ui::Section {
                title: String::new(),
                columns: false,
                controls: vec![Control::MediaHero {
                    title: hero_title.into(),
                    subtitle: "Author · 1.0".into(),
                    hint: String::new(),
                    image_url: None,
                    actions: Vec::new(),
                }],
            }],
        });
        panel.view = Some(view.into());
    }
    let mut root = None;
    let (view, cx) = cx.add_window_view(|_, cx| {
        let (r, mut p) = fixture(cx);
        root = Some(r);
        p.set_host_back_navigation(true);
        with_page(&mut p, "Lazy Builder");
        p
    });
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1000.), px(700.)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("native-media-hero-title").is_some());
    assert!(
        cx.debug_bounds("native-subpage-title").is_none(),
        "the page title must not be repeated above a hero that already shows it"
    );
    view.update(cx, |p, cx| {
        with_page(p, "Another heading");
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("native-subpage-title").is_some());
    std::fs::remove_dir_all(root.unwrap()).unwrap();
}
#[gpui::test]
fn the_host_replaces_its_button_with_progress_and_then_with_its_own_view(cx: &mut TestAppContext) {
    struct Answer;
    impl gpui::Render for Answer {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut Context<Self>,
        ) -> impl gpui::IntoElement {
            gpui::div()
                .debug_selector(|| "host-answer".into())
                .h(px(40.))
        }
    }
    let mut root = None;
    let requests = std::rc::Rc::new(std::cell::Cell::new(0));
    let (view, cx) = cx.add_window_view(|_, cx| {
        let (path, mut panel) = fixture(cx);
        root = Some(path);
        let mut view = (*panel.view.take().unwrap()).clone();
        let section = &mut view.categories[0].sections[0];
        section.columns = false;
        section.controls = vec![Control::Host {
            id: "command".into(),
            label: "Command".into(),
            enabled: true,
        }];
        panel.view = Some(view.into());
        let requests = requests.clone();
        cx.subscribe(&cx.entity(), move |_, _, event, _| {
            if matches!(event, super::Event::Host(id) if id == "command") {
                requests.set(requests.get() + 1);
            }
        })
        .detach();
        panel
    });
    cx.run_until_parked();
    let click = |cx: &mut gpui::VisualTestContext| {
        let button = cx.debug_bounds("native-host-command").unwrap();
        cx.simulate_click(button.center(), Modifiers::default());
        cx.run_until_parked();
    };
    click(cx);
    assert_eq!(requests.get(), 1);
    view.update(cx, |panel, cx| {
        panel.set_host_slot("command", Some(super::HostSlot::Pending("Wait".into())), cx);
    });
    cx.run_until_parked();
    click(cx);
    assert_eq!(requests.get(), 1);
    view.update(cx, |panel, cx| {
        let answer = cx.new(|_| Answer);
        panel.set_host_slot("command", Some(super::HostSlot::Content(answer.into())), cx);
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("native-host-command").is_none());
    assert!(cx.debug_bounds("host-answer").unwrap().size.width > px(300.));
    std::fs::remove_dir_all(root.unwrap()).unwrap();
}
#[gpui::test]
fn a_save_leaves_other_controls_interactive(cx: &mut TestAppContext) {
    let mut root = None;
    let (view, cx) = cx.add_window_view(|_, cx| {
        let (path, mut panel) = fixture(cx);
        root = Some(path);
        panel.request = Some(super::backend::Request { id: Some("scale".into()), job: false, started: std::time::Instant::now() });
        panel
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let shortcut = cx.debug_bounds("native-key-key").unwrap();
    cx.simulate_click(shortcut.center(), Modifiers::default());
    view.update(cx, |panel, cx| {
        assert_eq!(panel.capturing.as_deref(), Some("key"));
        assert!(!panel.busy());
        assert!(!panel.action_enabled("scale"));
        panel.trigger_action("unrelated".into(), cx);
        assert_eq!(panel.queued_actions.front().unwrap().action.id, "unrelated");
    });
    std::fs::remove_dir_all(root.unwrap()).unwrap();
}

#[gpui::test]
fn a_refused_number_is_sent_only_once(cx: &mut TestAppContext) {
    let number = |id: &str| Control::OptionalNumberField {
        id: id.into(),
        value: Some(30),
        min: 1,
        max: 900,
        step: 1,
        placeholder: String::new(),
    };
    let show = |panel: &mut Panel, control| {
        let mut view = panel.view.as_deref().unwrap().clone();
        view.categories[0].sections[0].controls = vec![control];
        panel.view = Some(view.into());
    };
    let mut root = None;
    let (view, cx) = cx.add_window_view(|_, cx| {
        let (path, mut panel) = fixture(cx);
        root = Some(path);
        show(&mut panel, number("seconds"));
        panel
    });
    let refusals = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = refusals.clone();
    cx.update(|window, cx| {
        window.activate_window();
        cx.subscribe(&view, move |_, event, _| {
            if matches!(event, super::Event::ActionFailed(_)) {
                count.set(count.get() + 1);
            }
        })
        .detach();
    });
    cx.run_until_parked();
    let content = |cx: &mut gpui::VisualTestContext| {
        view.read_with(cx, |panel, cx| panel.inputs["seconds"].read(cx).content.to_string())
    };
    // The add-on does not exist, so every action is refused.
    let field = cx.debug_bounds("native-input-box-seconds").unwrap();
    cx.simulate_click(field.center(), Modifiers::default());
    cx.simulate_input("5000");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!((refusals.get(), content(cx).as_str()), (1, "30"));
    // A correction in progress survives, and is not sent when a refresh takes the field away.
    cx.simulate_input("1");
    let typed = content(cx);
    assert_ne!(typed, "30");
    view.update(cx, |panel, cx| {
        show(panel, number("seconds"));
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(content(cx), typed);
    view.update(cx, |panel, cx| {
        show(panel, number("another"));
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(refusals.get(), 1);
    std::fs::remove_dir_all(root.unwrap()).unwrap();
}

#[gpui::test]
fn a_file_that_does_not_open_is_reported_without_holding_the_panel(cx: &mut TestAppContext) {
    let mut root = None;
    let (view, cx) = cx.add_window_view(|_, cx| {
        let (path, panel) = fixture(cx);
        root = Some(path);
        panel
    });
    let notice = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let shown = notice.clone();
    cx.update(|_, cx| {
        cx.subscribe(&view, move |_, event, _| {
            if let super::Event::ActionFailed(message) = event {
                *shown.borrow_mut() = message.clone();
            }
        })
        .detach();
    });
    // Refused before any program of the desktop is started.
    let missing = root.as_ref().unwrap().join("missing.mkv");
    view.update(cx, |panel, cx| {
        panel.open_local_file(missing.to_string_lossy().into_owned(), cx);
        assert!(!panel.busy() && panel.request.is_none());
    });
    cx.run_until_parked();
    assert!(notice.borrow().starts_with("Não consegui abrir o arquivo."));
    std::fs::remove_dir_all(root.unwrap()).unwrap();
}

#[gpui::test]
fn selecting_proxy_does_not_start_a_service_or_write_game_files(cx: &mut TestAppContext) {
    let mut root = None;
    let (view, cx) = cx.add_window_view(|_, cx| {
        let (r, p) = fixture(cx);
        root = Some(r);
        p
    });
    view.update(cx, |s, cx| {
        s.load(
            Some(Action {
                id: "proxy".into(),
                value: Some("winmm.dll".into()),
            }),
            cx,
        );
        assert!(!s.busy);
        assert!(s.session.is_none());
        assert!(s.task.is_none());
        assert_eq!(s.selected["proxy"], "winmm.dll");
    });
    std::fs::remove_dir_all(root.unwrap()).unwrap();
}

#[gpui::test]
fn mods_layout_stacked_tiles_item_cards_and_fullscreen_catalog_render_bounds(cx: &mut TestAppContext) {
    let root =
        std::env::temp_dir().join(format!("peligames-native-mods-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let host = DesktopServices::open(root.join("profile")).unwrap();
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut p = Panel::unloaded(
            host,
            "nexus".into(),
            peligames_addon_kit::manifest::Target::GameMods,
            "game".into(),
            ui::Context {
                language: "pt-BR".into(),
                ..Default::default()
            },
            cx,
        );
        p.category = "mods".into();
        p.view = Some(View {
            title: "Nexus Mods".into(),
            notice: None,
            refresh_ms: None,
            subpage: None,
            select_category: None,
            categories: vec![ui::Category {
                id: "mods".into(),
                label: "Mods".into(),
                hint: "Mods hint".into(),
                hide_header: true,
                enabled: true,
                icon: "mods".into(),
                sections: vec![ui::Section {
                    title: String::new(),
                    columns: false,
                    controls: vec![Control::Split {
                        left_percent: 78,
                        left: vec![
                            Control::Toolbar {
                                text: "1 selecionado".into(),
                                controls: vec![
                                    Control::IconButton {
                                        id: "mods.batch.enable".into(),
                                        icon: "connection-chainLinked".into(),
                                        label: "Enable".into(),
                                        enabled: true,
                                        danger: false,
                                        confirmation: None,
                                    },
                                    Control::ToolButton {
                                        id: "mods.search.toggle".into(),
                                        icon: "search".into(),
                                        label: "Buscar".into(),
                                        active: true,
                                        enabled: true,
                                    },
                                ],
                            },
                            Control::Input {
                                id: "mods.filter".into(),
                                label: String::new(),
                                placeholder: "Buscar mod instalado".into(),
                                value: String::new(),
                                submit_label: String::new(),
                                enabled: true,
                            },
                            Control::ScrollList {
                                id: "mods.list".into(),
                                max_height: 327,
                                items: (1..=7)
                                    .map(|n| Control::Item {
                                        badge: Some(n.to_string()),
                                        leading: vec![Control::Check {
                                            id: format!("mods.pick.m{n}"),
                                            label: String::new(),
                                            hint: String::new(),
                                            checked: n == 1,
                                            enabled: true,
                                        }],
                                        title: if n == 1 {
                                            "BepInExPack_Valheim".into()
                                        } else {
                                            format!("Valheim Mod {n}")
                                        },
                                        subtitle: "v5.4 · Nexus Mods · 0.7 MB".into(),
                                        accent: None,
                                        actions: vec![
                                            Control::IconButton {
                                                id: format!("mods.info.m{n}"),
                                                icon: "library-info".into(),
                                                label: "Info".into(),
                                                enabled: true,
                                                danger: false,
                                                confirmation: None,
                                            },
                                            Control::Switch {
                                                appearance: ui::SwitchStyle::Rail,
                                                id: format!("mods.toggle.m{n}"),
                                                label: String::new(),
                                                hint: String::new(),
                                                enabled: true,
                                                checked: true,
                                                on: "true".into(),
                                                off: "false".into(),
                                            },
                                        ],
                                        reorder: Some(ui::ReorderItem {
                                            action: "mods.reorder".into(),
                                            group: "mods".into(),
                                            value: format!("m{n}"),
                                        }),
                                    })
                                    .collect(),
                            },
                        ],
                        right: vec![Control::TileGrid {
                            stack: true,
                            tiles: vec![
                                ui::ActionTile {
                                    id: "mods.tile.catalog".into(),
                                    label: "Catálogo Nexus".into(),
                                    icon: "hub-puzzle".into(),
                                    enabled: true,
                                    highlight: true,
                                    extensions: Vec::new(),
                                },
                                ui::ActionTile {
                                    id: "mods.import".into(),
                                    label: "Mod Local".into(),
                                    icon: "plusCircle".into(),
                                    enabled: true,
                                    highlight: false,
                                    extensions: vec!["zip".into()],
                                },
                            ],
                        }],
                    }],
                }],
            }],
        }.into());
        p
    });
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();

    let scroll_list = cx.debug_bounds("native-scroll-mods.list").unwrap();
    let cat_tile = cx.debug_bounds("native-tile-mods.tile.catalog").unwrap();
    let local_tile = cx.debug_bounds("native-tile-mods.import").unwrap();
    let info_btn = cx.debug_bounds("native-icon-mods.info.m1").unwrap();
    let info_btn_2 = cx.debug_bounds("native-icon-mods.info.m2").unwrap();
    let rail_sw = cx.debug_bounds("native-switch-mods.toggle.m1").unwrap();
    let search_box = cx.debug_bounds("native-input-box-mods.filter").unwrap();
    let batch_btn = cx.debug_bounds("native-icon-mods.batch.enable").unwrap();
    let search_btn = cx.debug_bounds("native-tool-mods.search.toggle").unwrap();
    assert!(
        search_btn.left() > batch_btn.right(),
        "Buscar button must sit on the right of batch toolbar"
    );
    assert!(
        search_btn.bottom() <= search_box.top(),
        "Top toolbar must sit above search input"
    );
    assert!(
        search_box.bottom() <= scroll_list.top(),
        "Search input must sit above mods list"
    );
    assert!(
        scroll_list.size.height <= px(329.),
        "ScrollList must cap visible mods at max_height (got {:?})",
        scroll_list.size.height
    );
    assert!(
        info_btn_2.top() - info_btn.bottom() >= px(24.),
        "ScrollList mod cards must be vertically separated"
    );
    assert!(cat_tile.size.width >= px(108.));
    assert!(local_tile.top() > cat_tile.bottom(), "Mod Local must stack below Catálogo Nexus");
    assert!(rail_sw.left() > info_btn.right());

    // Rows are dropped before or after another one, or moved by keyboard. A pending
    // request keeps the resulting actions queued so they can be inspected.
    view.update(cx, |p, _| {
        p.request = Some(super::backend::Request { id: None, job: false, started: std::time::Instant::now() });
    });
    let row = |cx: &mut gpui::VisualTestContext, n: usize| {
        cx.debug_bounds(["", "native-row-mods.reorder:m1", "native-row-mods.reorder:m2", "native-row-mods.reorder:m3"][n]).unwrap()
    };
    let queued = |cx: &mut gpui::VisualTestContext| {
        view.update(cx, |p, _| p.queued_actions.drain(..).map(|q| (q.action.id, q.action.value)).collect::<Vec<_>>())
    };
    let (first, third) = (row(cx, 1), row(cx, 3));
    let grab = gpui::point(first.left() + px(180.), first.center().y);
    let left = gpui::MouseButton::Left;
    cx.simulate_mouse_down(grab, left, Modifiers::default());
    cx.simulate_mouse_move(grab + gpui::point(px(0.), px(12.)), left, Modifiers::default());
    let destination = gpui::point(grab.x, third.bottom() - px(8.));
    cx.simulate_mouse_move(destination, left, Modifiers::default());
    cx.run_until_parked();
    let marker = cx.debug_bounds("native-row-drop-marker").expect("drop marker");
    assert!(marker.top() >= third.bottom(), "marker sits after the row under its lower half");
    cx.simulate_mouse_up(destination, left, Modifiers::default());
    assert_eq!(queued(cx), [("mods.reorder".to_string(), Some("m1:m3:after".to_string()))]);

    // Holding a button of the row never starts a drag.
    let button = info_btn.center();
    cx.simulate_mouse_down(button, left, Modifiers::default());
    cx.simulate_mouse_move(destination, left, Modifiers::default());
    cx.simulate_mouse_up(destination, left, Modifiers::default());
    assert!(queued(cx).is_empty());

    cx.simulate_click(grab, Modifiers::default());
    cx.simulate_keystrokes("down alt-down");
    assert_eq!(queued(cx), [("mods.reorder".to_string(), Some("m1:down".to_string()))]);
    view.update(cx, |p, _| p.request = None);

    // Clicking anywhere on live search input focuses it and keystrokes are never overwritten by stale views.
    cx.simulate_click(search_box.center(), Modifiers::default());
    cx.simulate_keystrokes("val");
    cx.run_until_parked();
    view.update(cx, |p, cx| {
        assert_eq!(p.inputs["mods.filter"].read(cx).content.as_ref(), "val");
        assert_eq!(p.input_seed.get("mods.filter").map(String::as_str), Some("val"));
        assert!(p.debounce_tasks.remove("mods.filter").is_some());
        if let Some(v) = p.view.as_mut().map(std::sync::Arc::make_mut)
            && let Control::Split { left, .. } = &mut v.categories[0].sections[0].controls[0]
            && let Control::Input { value, .. } = &mut left[1]
        {
            *value = "v".into();
        }
        cx.notify();
    });
    cx.run_until_parked();
    view.update(cx, |p, cx| {
        assert_eq!(
            p.inputs["mods.filter"].read(cx).content.as_ref(),
            "val",
            "stale backend view must never clobber typed search query"
        );
    });

    // Closing and reopening live search prunes old input state and focuses newly created input.
    view.update(cx, |p, cx| {
        if let Some(v) = p.view.as_mut().map(std::sync::Arc::make_mut)
            && let Control::Split { left, .. } = &mut v.categories[0].sections[0].controls[0]
        {
            left.remove(1);
        }
        p.retain_view_inputs();
        assert!(!p.inputs.contains_key("mods.filter"));
        cx.notify();
    });
    cx.run_until_parked();
    view.update(cx, |p, cx| {
        if let Some(v) = p.view.as_mut().map(std::sync::Arc::make_mut)
            && let Control::Split { left, .. } = &mut v.categories[0].sections[0].controls[0]
        {
            left.insert(
                1,
                Control::Input {
                    id: "mods.filter".into(),
                    label: String::new(),
                    placeholder: "Buscar mod instalado".into(),
                    value: String::new(),
                    submit_label: String::new(),
                    enabled: true,
                },
            );
        }
        p.focus_new_live = true;
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        let p = view.read(cx);
        assert_eq!(p.inputs["mods.filter"].read(cx).content.as_ref(), "");
        assert!(
            p.inputs["mods.filter"].focus_handle(cx).is_focused(w),
            "reopening Buscar should auto-focus freshly mounted live search input"
        );
    });

    // Clicking Catálogo Nexus tile dispatches `mods.tile.catalog` through Panel::load. No
    // add-on is installed here, so the refusal of the action reaches the host as a notice.
    let failures = std::rc::Rc::new(std::cell::Cell::new(0));
    let failed = failures.clone();
    cx.update(|_, cx| {
        cx.subscribe(&view, move |_, event, _| {
            if let super::Event::ActionFailed(_) = event {
                failed.set(failed.get() + 1);
            }
        })
        .detach();
    });
    cx.simulate_click(cat_tile.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(failures.get(), 1, "clicking Catálogo Nexus must call the add-on once");
    view.update(cx, |p, _| {
        assert!(!p.busy() && p.request.is_none());
        assert!(p.error.is_none(), "a refused action keeps the page: {:?}", p.error);
    });

    // Simulate switching to full-screen catalog subpage
    view.update(cx, |p, cx| {
        if let Some(v) = p.view.as_mut().map(std::sync::Arc::make_mut) {
            v.subpage = Some(ui::Subpage {
                title: "Catálogo Nexus".into(),
                subtitle: "Valheim".into(),
                breadcrumbs: Vec::new(),
                back_id: "catalog.close".into(),
                back_label: "Voltar ao jogo".into(),
                fullscreen: true,
                sections: vec![ui::Section {
                    title: String::new(),
                    columns: false,
                    controls: vec![
                        ui::Control::Inline {
                            controls: vec![
                                ui::Control::PillTabs {
                                    id: "catalog.feed".into(),
                                    value: "all".into(),
                                    choices: vec![ui::Choice {
                                        value: "all".into(),
                                        label: "Todos".into(),
                                    }],
                                    enabled: true,
                                },
                                ui::Control::Link {
                                    label: "Catálogo completo no site".into(),
                                    url: "https://www.nexusmods.com/valheim/mods/".into(),
                                },
                            ],
                        },
                        ui::Control::Split {
                            left_percent: 50,
                            left: vec![ui::Control::Input {
                                id: "catalog.search".into(),
                                label: String::new(),
                                placeholder: "Buscar mods".into(),
                                value: String::new(),
                                submit_label: "Buscar".into(),
                                enabled: true,
                            }],
                            right: vec![ui::Control::Input {
                                id: "catalog.lookup".into(),
                                label: String::new(),
                                placeholder: "ID ou URL".into(),
                                value: String::new(),
                                submit_label: "Visualizar".into(),
                                enabled: true,
                            }],
                        },
                        ui::Control::MediaGrid {
                            items: vec![ui::MediaCard {
                                id: "catalog.open_mod.1".into(),
                                title: "Sample Mod".into(),
                                subtitle: "Author · 1.0".into(),
                                meta: "10 downloads".into(),
                                summary: "Summary".into(),
                                image_url: None,
                                badge: None,
                                loading: false,
                                enabled: true,
                            }],
                        },
                        ui::Control::Pagination {
                            page: 1,
                            total_pages: 3,
                            prev_id: "catalog.page_prev".into(),
                            next_id: "catalog.page_next".into(),
                            page_size_id: Some("catalog.page_size".into()),
                            page_size: Some("20".into()),
                            page_sizes: vec![ui::Choice {
                                value: "20".into(),
                                label: "20 por página".into(),
                            }],
                            enabled: true,
                        },
                    ],
                }],
            });
        }
        cx.notify();
    });
    cx.run_until_parked();
    let media_card = cx.debug_bounds("native-media-catalog.open_mod.1").unwrap();
    let back_btn = cx.debug_bounds("native-subpage-back-catalog.close").unwrap();
    assert!(media_card.size.width > px(200.) && media_card.size.height > px(100.));
    assert!(back_btn.size.width > px(60.));
    view.update(cx, |p, cx| {
        assert!(p.is_frameless());
        assert_eq!(
            p.fullscreen_back(),
            Some(("catalog.close".into(), "Voltar ao jogo".into(), true))
        );
        p.set_host_back_navigation(true);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("native-subpage-back-catalog.close").is_none());

    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn parent_render_update_and_animation_frames_with_scroll_list_do_not_panic(
    cx: &mut TestAppContext,
) {
    for step in 0..=100 {
        let t = step as f32 / 100.;
        let angle = super::controls::tile_nudge_degrees(t).to_radians();
        let _ = gpui::Transformation::rotate(gpui::radians(angle));
    }
    use gpui::{Entity, IntoElement, Render, Window, div, prelude::*};
    struct Parent(Entity<Panel>);
    impl Render for Parent {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.0.update(cx, |p, _| p.set_reduce_motion(false));
            div().size_full().child(self.0.clone())
        }
    }
    let root =
        std::env::temp_dir().join(format!("peligames-native-parent-anim-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let host = DesktopServices::open(root.join("profile")).unwrap();
    let mut panel_ref = None;
    let (_window, cx) = cx.add_window_view(|_, cx| {
        let panel = cx.new(|cx| {
            let mut p = Panel::unloaded(
                host,
                "nexus".into(),
                peligames_addon_kit::manifest::Target::GameMods,
                "game".into(),
                ui::Context {
                    language: "pt-BR".into(),
                    directory: None,
                    native_game: true,
                    running: false,
                    overview: false,
                    optiscaler_recommended: false,
                    menu_shortcuts: Default::default(),
                    graphics_devices: Default::default(),
                    game_id: Some("steam_892970".into()),
                    game_name: Some("Valheim".into()),
                    launcher: Some("steam".into()),
                    app_id: Some("892970".into()),
                    prefix: None,
                    proton: None,
                    executable: None,
                    launch: None,
                },
                cx,
            );
            p.category = "mods".into();
            p.view = Some(View {
                title: "Nexus Mods".into(),
                notice: None,
                refresh_ms: None,
                subpage: None,
                select_category: None,
                categories: vec![ui::Category {
                    id: "mods".into(),
                    label: "Mods".into(),
                    hint: "Hint".into(),
                    hide_header: true,
                    enabled: true,
                    icon: "mods".into(),
                    sections: vec![ui::Section {
                        title: String::new(),
                        columns: false,
                        controls: vec![Control::Split {
                            left_percent: 78,
                            left: vec![
                                Control::Input {
                                    id: "mods.filter".into(),
                                    label: String::new(),
                                    placeholder: "Buscar mod instalado".into(),
                                    value: String::new(),
                                    submit_label: String::new(),
                                    enabled: true,
                                },
                                Control::ScrollList {
                                    id: "mods.list".into(),
                                    max_height: 318,
                                    items: (1..=18)
                                        .map(|n| Control::Item {
                                            badge: Some(n.to_string()),
                                            leading: Vec::new(),
                                            title: format!("Mod {n}"),
                                            subtitle: "v1.0".into(),
                                            accent: Some(true),
                                            actions: Vec::new(),
                                            reorder: None,
                                        })
                                        .collect(),
                                },
                            ],
                            right: vec![Control::TileGrid {
                                stack: true,
                                tiles: vec![ui::ActionTile {
                                    id: "mods.tile.catalog".into(),
                                    label: "Catálogo Nexus".into(),
                                    icon: "hub-puzzle".into(),
                                    enabled: true,
                                    highlight: true,
                                    extensions: Vec::new(),
                                }],
                            }],
                        }],
                    }],
                }],
            }.into());
            p
        });
        panel_ref = Some(panel.clone());
        Parent(panel)
    });
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();
    let cat_center = cx.debug_bounds("native-tile-mods.tile.catalog").unwrap().center();
    let list_center = cx.debug_bounds("native-scroll-mods.list").unwrap().center();
    cx.simulate_mouse_move(cat_center, None, Modifiers::default());
    cx.simulate_mouse_move(list_center, None, Modifiers::default());
    for _ in 0..80 {
        cx.background_executor
            .advance_clock(std::time::Duration::from_millis(100));
        cx.refresh().unwrap();
        cx.run_until_parked();
    }
    let _ = panel_ref;
    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn empty_state_centers_labeled_square_tiles_and_lifts_on_hover(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!(
        "peligames-native-empty-state-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let host = DesktopServices::open(root.join("profile")).unwrap();
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut p = Panel::unloaded(
            host,
            "nexus".into(),
            peligames_addon_kit::manifest::Target::GameMods,
            "game".into(),
            ui::Context {
                language: "pt-BR".into(),
                ..Default::default()
            },
            cx,
        );
        p.nav_time_override = Some(0.);
        p.category = "mods".into();
        p.view = Some(View {
            title: "Nexus Mods".into(),
            notice: None,
            refresh_ms: None,
            subpage: None,
            select_category: None,
            categories: vec![ui::Category {
                id: "mods".into(),
                label: "Mods".into(),
                hint: "Hint".into(),
                hide_header: true,
                enabled: true,
                icon: "mods".into(),
                sections: vec![ui::Section {
                    title: String::new(),
                    columns: false,
                    controls: vec![Control::EmptyState {
                        title: "Nenhum mod instalado".into(),
                        subtitle: "Procure no catálogo do Nexus ou instale um arquivo baixado."
                            .into(),
                        actions: vec![
                            ui::ActionTile {
                                id: "mods.tile.catalog.empty".into(),
                                label: "Catálogo Nexus".into(),
                                icon: "hub-puzzle".into(),
                                enabled: true,
                                highlight: true,
                                extensions: Vec::new(),
                            },
                            ui::ActionTile {
                                id: "mods.import".into(),
                                label: "Mod Local".into(),
                                icon: "plusCircle".into(),
                                enabled: true,
                                highlight: false,
                                extensions: vec!["zip".into()],
                            },
                        ],
                    }],
                }],
            }],
        }.into());
        p
    });
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();

    let empty = cx.debug_bounds("native-empty-state").unwrap();
    let cat_label = cx
        .debug_bounds("native-empty-label-mods.tile.catalog.empty")
        .unwrap();
    let local_label = cx.debug_bounds("native-empty-label-mods.import").unwrap();
    let cat = cx.debug_bounds("native-tile-mods.tile.catalog.empty").unwrap();
    let local = cx.debug_bounds("native-tile-mods.import").unwrap();

    assert!(empty.size.width > px(400.));
    assert!(
        cat_label.bottom() <= cat.top(),
        "Catálogo label must sit above its square"
    );
    assert!(
        local_label.bottom() <= local.top(),
        "Mod Local label must sit above its square"
    );
    assert!(
        local.left() > cat.right(),
        "Empty state squares must sit side-by-side"
    );
    assert!((local.top() - cat.top()).abs() <= px(1.));
    assert!((cat.size.width - px(94.)).abs() <= px(1.));
    assert!((cat.size.height - px(94.)).abs() <= px(1.));
    assert!((local.size.width - px(94.)).abs() <= px(1.));
    assert!((local.size.height - px(94.)).abs() <= px(1.));

    cx.simulate_mouse_move(cat.center(), None, Modifiers::default());
    cx.run_until_parked();
    view.read_with(cx, |p, _| {
        assert_eq!(
            p.hovered_tile.as_deref(),
            Some("mods.tile.catalog.empty")
        );
    });
    let start_hover = cx.debug_bounds("native-tile-mods.tile.catalog.empty").unwrap();
    assert_eq!(start_hover.top(), cat.top());
    view.update(cx, |p, cx| {
        p.nav_time_override = Some(0.15);
        cx.notify();
    });
    cx.run_until_parked();
    let mid_hover = cx.debug_bounds("native-tile-mods.tile.catalog.empty").unwrap();
    assert!(mid_hover.top() < cat.top() && mid_hover.top() > cat.top() - px(3.));
    view.update(cx, |p, cx| {
        p.nav_time_override = Some(0.31);
        cx.notify();
    });
    cx.run_until_parked();
    let hovered_cat = cx.debug_bounds("native-tile-mods.tile.catalog.empty").unwrap();
    let local_after = cx.debug_bounds("native-tile-mods.import").unwrap();
    assert!(
        hovered_cat.top() < cat.top() && (cat.top() - hovered_cat.top()) >= px(2.),
        "Hovered square must lift upward: before={:?}, after={:?}",
        cat.top(),
        hovered_cat.top()
    );
    assert_eq!(local_after.top(), local.top());

    cx.simulate_mouse_move(point(px(2.), px(2.)), None, Modifiers::default());
    cx.run_until_parked();
    view.read_with(cx, |p, _| {
        assert!(p.hovered_tile.is_none());
    });
    view.update(cx, |p, cx| {
        p.nav_time_override = Some(0.62);
        cx.notify();
    });
    cx.run_until_parked();
    let restored_cat = cx.debug_bounds("native-tile-mods.tile.catalog.empty").unwrap();
    assert_eq!(restored_cat.top(), cat.top());

    // Every square moves the same way, not only the highlighted one.
    cx.simulate_mouse_move(local.center(), None, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(cx.debug_bounds("native-tile-mods.import").unwrap().top(), local.top());
    view.update(cx, |p, cx| {
        p.nav_time_override = Some(0.77);
        cx.notify();
    });
    cx.run_until_parked();
    let mid_local = cx.debug_bounds("native-tile-mods.import").unwrap();
    assert!(mid_local.top() < local.top() && mid_local.top() > local.top() - px(3.));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn nexus_category_icons_exist_as_shell_svgs() {
    use gpui::AssetSource as _;
    let assets = crate::widgets::icons::Assets;
    for name in [
        "mods",
        "menu-cube",
        "search",
        "download",
        "list",
        "folder",
        "floppy",
        "bug",
        "settings",
        "info-title",
    ] {
        let bytes = assets
            .load(&format!("{name}.svg"))
            .expect("asset load")
            .unwrap_or_else(|| panic!("missing shell icon {name}.svg"));
        assert!(!bytes.is_empty(), "empty shell icon {name}.svg");
    }
}

#[gpui::test]
fn sidebar_hover_expands_from_center_and_selection_switches_active_category(
    cx: &mut TestAppContext,
) {
    let root = std::env::temp_dir().join(format!(
        "peligames-native-sidebar-ui-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let host = DesktopServices::open(root.join("profile")).unwrap();
    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut p = Panel::unloaded(
            host,
            "nexus".into(),
            peligames_addon_kit::manifest::Target::GameMods,
            "game".into(),
            ui::Context {
                language: "pt-BR".into(),
                ..Default::default()
            },
            cx,
        );
        p.nav_time_override = Some(0.0);
        p.category = "mods".into();
        p.view = Some(View {
            title: "Nexus Mods".into(),
            notice: None,
            refresh_ms: None,
            subpage: None,
            select_category: None,
            categories: vec![
                ui::Category {
                    id: "mods".into(),
                    label: "Mods".into(),
                    hint: String::new(),
                    hide_header: false,
                    enabled: true,
                    icon: "mods".into(),
                    sections: Vec::new(),
                },
                ui::Category {
                    id: "catalog".into(),
                    label: "Catálogo e coleções".into(),
                    hint: String::new(),
                    hide_header: false,
                    enabled: true,
                    icon: "search".into(),
                    sections: Vec::new(),
                },
                ui::Category {
                    id: "order".into(),
                    label: "Ordem e plugins".into(),
                    hint: String::new(),
                    hide_header: false,
                    enabled: false,
                    icon: "list".into(),
                    sections: Vec::new(),
                },
            ],
        }.into());
        p
    });
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1000.), px(700.)));
    cx.run_until_parked();

    view.update(cx, |p, _| {
        assert!(p.nav_initialized);
        let mut motion = p.nav_motion.borrow_mut();
        assert_eq!(motion.sample_color("select:mods", true, 0.0, false, 0.26), 1.0);
        assert!(!motion.moving(0.0));
    });

    let mods_bounds = cx.debug_bounds("native-category-mods").unwrap();
    let catalog_bounds = cx.debug_bounds("native-category-catalog").unwrap();
    let order_bounds = cx.debug_bounds("native-category-order").unwrap();

    // Hover enabled category at t = 1.0 -> expands outward from center.
    view.update(cx, |p, _| {
        p.nav_time_override = Some(1.0);
    });
    cx.simulate_mouse_move(catalog_bounds.center(), None, Modifiers::default());
    cx.run_until_parked();
    view.read_with(cx, |p, _| {
        assert_eq!(p.hovered_category.as_deref(), Some("catalog"));
    });

    view.update(cx, |p, cx| {
        p.nav_time_override = Some(1.08);
        cx.notify();
    });
    cx.run_until_parked();
    view.update(cx, |p, _| {
        let mut motion = p.nav_motion.borrow_mut();
        let mid = motion.sample_color("hover:catalog", true, 1.08, false, 0.24);
        assert!(mid > 0.0 && mid < 1.0, "expected mid hover progress, got {mid}");
        assert!(motion.moving(1.08));
        let (left, span) = super::sidebar::hover_span_bounds(10., 160., mid);
        assert!((left + span * 0.5 - 90.).abs() < 1e-4);
        assert!(span > 0. && span < 160.);
    });

    view.update(cx, |p, cx| {
        p.nav_time_override = Some(1.35);
        cx.notify();
    });
    cx.run_until_parked();
    view.update(cx, |p, _| {
        let mut motion = p.nav_motion.borrow_mut();
        assert_eq!(motion.sample_color("hover:catalog", true, 1.35, false, 0.24), 1.0);
        assert!(!motion.moving(1.35));
    });

    // Hovering disabled category must not activate hover.
    cx.simulate_mouse_move(order_bounds.center(), None, Modifiers::default());
    cx.run_until_parked();
    view.read_with(cx, |p, _| {
        assert_ne!(p.hovered_category.as_deref(), Some("order"));
    });

    // Clicking enabled category switches selection cleanly.
    view.update(cx, |p, _| {
        p.nav_time_override = Some(1.40);
    });
    cx.simulate_click(catalog_bounds.center(), Modifiers::default());
    cx.run_until_parked();
    view.update(cx, |p, cx| {
        assert_eq!(p.category, "catalog");
        p.nav_time_override = Some(1.50);
        cx.notify();
    });
    cx.run_until_parked();
    view.update(cx, |p, _| {
        let mut motion = p.nav_motion.borrow_mut();
        let cat_mid = motion.sample_color("select:catalog", true, 1.50, false, 0.26);
        let mods_mid = motion.sample_color("select:mods", false, 1.50, false, 0.26);
        assert!(cat_mid > 0.0 && cat_mid < 1.0);
        assert!(mods_mid > 0.0 && mods_mid < 1.0);
        assert!(motion.moving(1.50));
    });

    view.update(cx, |p, cx| {
        p.nav_time_override = Some(1.80);
        cx.notify();
    });
    cx.run_until_parked();
    view.update(cx, |p, _| {
        let mut motion = p.nav_motion.borrow_mut();
        assert_eq!(motion.sample_color("select:catalog", true, 1.80, false, 0.26), 1.0);
        assert_eq!(motion.sample_color("select:mods", false, 1.80, false, 0.26), 0.0);
        assert!(!motion.moving(1.80));
    });

    // Reduced motion snaps hover immediately without keeping animation active.
    view.update(cx, |p, _| {
        p.reduce_motion = true;
        p.nav_time_override = Some(2.0);
    });
    cx.simulate_mouse_move(mods_bounds.center(), None, Modifiers::default());
    cx.run_until_parked();
    view.update(cx, |p, _| {
        let mut motion = p.nav_motion.borrow_mut();
        assert_eq!(motion.sample_color("hover:mods", true, 2.0, true, 0.24), 1.0);
        assert!(!motion.moving(2.0));
    });

    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn callout_renders_explanatory_card_and_primary_login_button(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!(
        "peligames-native-callout-ui-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let host = DesktopServices::open(root.join("profile")).unwrap();
    let (_view, cx) = cx.add_window_view(|_, cx| {
        let mut p = Panel::unloaded(
            host,
            "nexus".into(),
            peligames_addon_kit::manifest::Target::GameMods,
            "game".into(),
            ui::Context {
                language: "pt-BR".into(),
                ..Default::default()
            },
            cx,
        );
        p.category = "mods".into();
        p.view = Some(View {
            title: "Nexus Mods".into(),
            notice: None,
            refresh_ms: None,
            select_category: None,
            subpage: Some(ui::Subpage {
                title: "Catálogo Nexus".into(),
                subtitle: "Palworld · Pesquise por nome em todo o catálogo Nexus deste jogo."
                    .into(),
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
                    controls: vec![Control::Callout {
                        icon: "connection-chainLinked".into(),
                        title: "Conecte sua conta do Nexus Mods".into(),
                        subtitle: "Para explorar, pesquisar e baixar mods online para Palworld diretamente pelo PeliGames, é necessário conectar uma conta do Nexus Mods.".into(),
                        items: vec![ui::CalloutItem {
                            icon: "hub-externallink".into(),
                            title: "Login seguro pelo navegador".into(),
                            text: "Legacy item".into(),
                        }],
                        actions: vec![
                            Control::Button {
                                id: "conn.login.primary".into(),
                                label: "Fazer login no navegador".into(),
                                enabled: true,
                                danger: false,
                                confirmation: None,
                            },
                            Control::Link {
                                label: "Criar conta no Nexus Mods".into(),
                                url: "https://users.nexusmods.com/register".into(),
                            },
                        ],
                    }],
                }],
            }),
            categories: Vec::new(),
        }.into());
        p
    });
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1100.), px(760.)));
    cx.run_until_parked();

    let panel_bounds = cx.debug_bounds("native-addon-panel").unwrap();
    let callout = cx.debug_bounds("native-callout").unwrap();
    let login_btn = cx
        .debug_bounds("native-action-conn.login.primary")
        .unwrap();
    let link_btn = cx
        .debug_bounds("native-link-https://users.nexusmods.com/register")
        .unwrap();

    assert!(callout.size.width > px(360.) && callout.size.height > px(160.));
    assert!(cx.debug_bounds("native-callout-items").is_none());
    assert!(
        (login_btn.size.height - link_btn.size.height).abs() <= px(0.5),
        "primary button and link button heights must match: login={login_btn:?} link={link_btn:?}"
    );
    assert!(
        (login_btn.top() - link_btn.top()).abs() <= px(0.5),
        "primary button and link button tops must align: login={login_btn:?} link={link_btn:?}"
    );
    assert!(
        (callout.center().x - panel_bounds.center().x).abs() <= px(4.),
        "callout must be horizontally centered inside panel"
    );
    assert!(login_btn.left() >= callout.left() && login_btn.right() <= callout.right());
    assert!(login_btn.top() >= callout.top() && login_btn.bottom() <= callout.bottom());

    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn select_category_and_view_redirect_update_active_category(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!(
        "peligames-native-select-cat-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let host = DesktopServices::open(root.join("profile")).unwrap();
    let sample_view = View {
        title: "Nexus Mods".into(),
        notice: None,
        refresh_ms: None,
        subpage: None,
        select_category: Some("downloads".into()),
        categories: vec![
            ui::Category {
                id: "mods".into(),
                label: "Mods".into(),
                hint: String::new(),
                hide_header: false,
                enabled: true,
                icon: "mods".into(),
                sections: Vec::new(),
            },
            ui::Category {
                id: "downloads".into(),
                label: "Downloads".into(),
                hint: String::new(),
                hide_header: false,
                enabled: true,
                icon: "download".into(),
                sections: Vec::new(),
            },
            ui::Category {
                id: "disabled".into(),
                label: "Disabled".into(),
                hint: String::new(),
                hide_header: false,
                enabled: false,
                icon: "settings".into(),
                sections: Vec::new(),
            },
        ],
    };

    assert_eq!(
        super::backend::resolve_category_selection("mods", true, None, &sample_view),
        "downloads"
    );
    let mut requested_view = sample_view.clone();
    requested_view.select_category = None;
    assert_eq!(
        super::backend::resolve_category_selection(
            "mods",
            false,
            Some("downloads"),
            &requested_view,
        ),
        "downloads"
    );
    assert_eq!(
        super::backend::resolve_category_selection(
            "mods",
            false,
            Some("disabled"),
            &requested_view,
        ),
        "mods"
    );

    let (view, cx) = cx.add_window_view(|_, cx| {
        let mut p = Panel::unloaded(
            host,
            "nexus".into(),
            peligames_addon_kit::manifest::Target::GameMods,
            "game".into(),
            ui::Context {
                language: "pt-BR".into(),
                ..Default::default()
            },
            cx,
        );
        p.category = "mods".into();
        p.view = Some(requested_view.into());
        p
    });
    view.update(cx, |p, cx| {
        p.select_category("downloads".into(), cx);
        assert_eq!(p.category, "downloads");
    });

    let _ = std::fs::remove_dir_all(&root);
}

#[gpui::test]
fn a_refreshed_log_follows_its_end_until_the_reader_moves_away(cx: &mut TestAppContext) {
    fn log_view(lines: std::ops::Range<usize>, latest: bool) -> View {
        View {
            title: "Example".into(),
            notice: None,
            refresh_ms: None,
            subpage: None,
            select_category: None,
            categories: vec![ui::Category {
                id: "main".into(),
                label: "Logs".into(),
                hint: String::new(),
                hide_header: true,
                enabled: true,
                icon: "logs".into(),
                sections: vec![ui::Section {
                    title: String::new(),
                    columns: false,
                    controls: vec![Control::LogViewer {
                        text: lines.map(|n| format!("line {n}\n")).collect(),
                        copy_label: "Copiar".into(),
                        more_id: None,
                        more_label: None,
                        empty_text: "Vazio".into(),
                        actions: if latest {
                            vec![Control::IconButton {
                                id: "logs.latest".into(),
                                icon: "logs".into(),
                                label: "Latest".into(),
                                enabled: true,
                                danger: false,
                                confirmation: None,
                            }]
                        } else {
                            Vec::new()
                        },
                    }],
                }],
            }],
        }
    }
    let mut root = None;
    let (view, cx) = cx.add_window_view(|_, cx| {
        let (r, mut p) = fixture(cx);
        root = Some(r);
        p.view = Some(log_view(0..2000, false).into());
        p
    });
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1000.), px(700.)));
    cx.run_until_parked();
    let show = |cx: &mut gpui::VisualTestContext, lines, latest| {
        view.update(cx, |p, cx| {
            p.view = Some(log_view(lines, latest).into());
            cx.notify();
        });
        cx.run_until_parked();
    };
    let list = view.update(cx, |p, _| p.scrolls["log-viewer"].list().unwrap().clone());
    let to_end = || f32::from(list.max_offset_for_scrollbar().height + list.scroll_px_offset_for_scrollbar().y);
    // More lines than the old limit of 1500, already showing the last one.
    assert_eq!(list.item_count(), 2000);
    assert!(to_end().abs() < 1.);
    assert!(list.bounds_for_item(1999).is_some());

    show(cx, 0..2010, false);
    assert!(to_end().abs() < 1. && list.bounds_for_item(2009).is_some(), "new lines are followed");

    let read = |index| list.scroll_to(gpui::ListOffset { item_ix: index, offset_in_item: px(3.) });
    let top = || (list.logical_scroll_top().item_ix, list.logical_scroll_top().offset_in_item);
    read(500);
    // The window of latest lines moved: line 500 is now 400 lines from the start.
    show(cx, 100..2030, false);
    assert_eq!((list.item_count(), top()), (1930, (400, px(3.))));
    // Earlier lines were loaded: the same line stays in place.
    show(cx, 0..2035, true);
    assert_eq!((list.item_count(), top()), (2035, (500, px(3.))));
    assert!(cx.debug_bounds("native-icon-logs.latest").is_some());
    // Back to the latest lines, which no longer include the one being read.
    show(cx, 1035..2035, false);
    assert!(list.item_count() == 1000 && to_end().abs() < 1.);
    // Another log starts at its end.
    read(3);
    show(cx, 5000..5400, false);
    assert!(list.item_count() == 400 && to_end().abs() < 1.);
    show(cx, 0..0, false);
    view.update(cx, |p, _| assert!(p.log.is_some()));
    std::fs::remove_dir_all(root.unwrap()).unwrap();
}
