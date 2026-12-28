//! Two columns with a fixed part over a list, and the pills shown in them.
use super::*;
use gpui::{Bounds, Pixels, ScrollDelta, ScrollWheelEvent, VisualTestContext};

fn switch_row(id: String) -> Control {
    Control::SettingRow {
        label: format!("Option {id}"),
        hint: String::new(),
        reorder: None,
        marker: None,
        icon: String::new(),
        controls: vec![Control::Switch {
            appearance: ui::SwitchStyle::Rail,
            id,
            label: String::new(),
            hint: String::new(),
            enabled: true,
            checked: false,
            on: "true".into(),
            off: "false".into(),
        }],
    }
}

fn pill(id: &str, selected: bool) -> Control {
    Control::TogglePill {
        id: id.into(),
        label: "Temperature".into(),
        selected,
        reorder: None,
    }
}

fn preview() -> Control {
    Control::PositionPreview {
        id: "place".into(),
        hint: "Click to move".into(),
        positions: (0..9)
            .map(|n| ui::Choice {
                value: if n == 4 {
                    String::new()
                } else {
                    format!("p-{n}")
                },
                label: n.to_string(),
            })
            .collect(),
        frame: ui::PreviewFrame {
            position: "top-left".into(),
            horizontal: false,
            font_scale: 1.,
            background_color: 0,
            background_opacity: 0.5,
            opacity: 1.,
            radius: 4.,
            offset_x: 0.,
            offset_y: 0.,
            lines: Vec::new(),
            graph_color: None,
        },
        actions: Vec::new(),
        footer: Vec::new(),
        status: "Saved".into(),
    }
}

fn list(id: &str, first: Vec<Control>) -> Control {
    let rows = (0..40).map(|n| switch_row(format!("{id}.{n}")));
    Control::ScrollList {
        id: id.into(),
        max_height: 900,
        items: first.into_iter().chain(rows).collect(),
    }
}

fn open<'a>(
    controls: Vec<Control>,
    size: gpui::Size<Pixels>,
    cx: &'a mut TestAppContext,
) -> (std::path::PathBuf, &'a mut VisualTestContext) {
    let mut root = None;
    let (_, cx) = cx.add_window_view(|_, cx| {
        let (path, mut panel) = fixture(cx);
        root = Some(path);
        panel.target = peligames_addon_kit::manifest::Target::Settings;
        let mut view = (*panel.view.take().unwrap()).clone();
        view.categories.truncate(1);
        let section = &mut view.categories[0].sections[0];
        section.columns = false;
        section.controls = controls;
        panel.view = Some(view.into());
        panel
    });
    cx.simulate_resize(size);
    // The columns follow the width the panel had when it was last drawn.
    for _ in 0..2 {
        cx.update(|window, _| window.refresh());
    }
    (root.unwrap(), cx)
}

fn two_columns() -> Vec<Control> {
    vec![Control::Split {
        left_percent: 50,
        left: vec![switch_row("fixed".into()), list("left", Vec::new())],
        right: vec![preview(), list("right", Vec::new())],
    }]
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is not on the screen"))
}

fn inside(outer: Bounds<Pixels>, inner: Bounds<Pixels>) -> bool {
    inner.left() >= outer.left()
        && inner.right() <= outer.right()
        && inner.top() >= outer.top()
        && inner.bottom() <= outer.bottom()
}

fn wheel(cx: &mut VisualTestContext, over: Bounds<Pixels>) {
    cx.simulate_event(ScrollWheelEvent {
        position: over.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-200.))),
        ..Default::default()
    });
    cx.update(|window, _| window.refresh());
}

#[gpui::test]
fn each_column_scrolls_under_its_fixed_part(cx: &mut TestAppContext) {
    let (root, cx) = open(two_columns(), size(px(1150.), px(820.)), cx);
    let (left, right) = (
        bounds(cx, "native-pane-left"),
        bounds(cx, "native-pane-right"),
    );
    assert_eq!(
        (left.top(), left.size.height),
        (right.top(), right.size.height)
    );
    assert!((left.size.width - right.size.width).abs() <= px(1.));
    assert!(left.right() < right.left());

    let stage = bounds(cx, "native-preview-stage-place");
    let (left_list, right_list) = (
        bounds(cx, "native-scroll-left"),
        bounds(cx, "native-scroll-right"),
    );
    assert!(inside(right, stage) && inside(right, right_list) && inside(left, left_list));
    assert!(stage.bottom() <= right_list.top());
    assert!(right_list.size.height > px(200.), "{:?}", right_list.size);

    let fixed = bounds(cx, "native-switch-fixed");
    let (row, other) = (
        bounds(cx, "native-switch-left.1"),
        bounds(cx, "native-switch-right.1"),
    );
    wheel(cx, left_list);
    assert!(
        cx.debug_bounds("native-switch-left.1")
            .is_none_or(|moved| moved.top() < row.top())
    );
    assert_eq!(bounds(cx, "native-switch-right.1"), other);
    assert_eq!(bounds(cx, "native-switch-fixed"), fixed);
    assert_eq!(bounds(cx, "native-preview-stage-place"), stage);
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn a_narrow_page_has_one_column_that_keeps_the_preview_in_view(cx: &mut TestAppContext) {
    let (root, cx) = open(two_columns(), size(px(600.), px(820.)), cx);
    let pane = bounds(cx, "native-pane-left");
    assert!(cx.debug_bounds("native-pane-right").is_none());
    assert!(cx.debug_bounds("native-scroll-right").is_none());
    let (stage, list) = (
        bounds(cx, "native-preview-stage-place"),
        bounds(cx, "native-scroll-left"),
    );
    assert!(inside(pane, stage) && inside(pane, list) && stage.bottom() <= list.top());
    // The options of the right column come after the ones of the left.
    for _ in 0..20 {
        wheel(cx, list);
    }
    assert!(cx.debug_bounds("native-switch-right.39").is_some());
    assert_eq!(bounds(cx, "native-preview-stage-place"), stage);
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn the_preview_uses_the_width_of_a_small_column(cx: &mut TestAppContext) {
    let (root, cx) = open(two_columns(), size(px(740.), px(820.)), cx);
    let (pane, stage) = (
        bounds(cx, "native-pane-right"),
        bounds(cx, "native-preview-stage-place"),
    );
    assert!(
        (stage.size.width - (pane.size.width - px(26.))).abs() < px(2.),
        "{pane:?} {stage:?}"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn a_split_without_two_lists_keeps_its_layout(cx: &mut TestAppContext) {
    let controls = vec![Control::Split {
        left_percent: 60,
        left: vec![list("left", Vec::new())],
        right: vec![preview()],
    }];
    let (root, cx) = open(controls, size(px(1150.), px(820.)), cx);
    assert!(cx.debug_bounds("native-pane-left").is_none());
    let (list, stage) = (
        bounds(cx, "native-scroll-left"),
        bounds(cx, "native-preview-stage-place"),
    );
    assert!(list.right() < stage.left());
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn a_pill_keeps_its_size_when_it_is_turned_on(cx: &mut TestAppContext) {
    let palettes = Control::PaletteChoices {
        id: "colors".into(),
        choices: [("Mono", true), ("Ocean", false)]
            .map(|(name, selected)| ui::PaletteChoice {
                name: name.into(),
                colors: vec![0xffffff; 4],
                selected,
            })
            .into(),
    };
    let pills = Control::Inline {
        controls: vec![pill("off", false), pill("on", true)],
    };
    let (root, cx) = open(vec![pills, palettes], size(px(1150.), px(820.)), cx);
    let (off, on) = (
        bounds(cx, "native-metric-off"),
        bounds(cx, "native-metric-on"),
    );
    assert_eq!((off.size.height, off.top()), (on.size.height, on.top()));
    assert!(off.right() < on.left());
    // Only the weight of the text differs.
    assert!(
        (off.size.width - on.size.width).abs() < px(6.),
        "{off:?} {on:?}"
    );
    let (mono, ocean) = (
        bounds(cx, "native-palette-colors-Mono"),
        bounds(cx, "native-palette-colors-Ocean"),
    );
    assert_eq!(
        (mono.size.height, mono.top()),
        (off.size.height, ocean.top())
    );
    // Four dots of 14 px that do not overlap fit beside the name and the mark.
    assert!(mono.size.width > px(4. * 14. + 3. * 4. + 14. + 16. + 24.));
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui::test]
fn controls_beside_a_list_end_where_its_rows_end(cx: &mut TestAppContext) {
    let field = Control::Input {
        id: "filter".into(),
        label: String::new(),
        placeholder: "Search".into(),
        value: String::new(),
        submit_label: String::new(),
        enabled: true,
    };
    let tiles = Control::TileGrid {
        stack: true,
        tiles: vec![ui::ActionTile {
            id: "add".into(),
            label: "Add".into(),
            icon: "plusCircle".into(),
            enabled: true,
            highlight: false,
            extensions: Vec::new(),
        }],
    };
    let split = Control::Split {
        left_percent: 78,
        left: vec![field, list("mods", Vec::new())],
        right: vec![tiles],
    };
    let (root, cx) = open(vec![split], size(px(1150.), px(820.)), cx);
    let (field, rows) = (
        bounds(cx, "native-input-box-filter"),
        bounds(cx, "native-scroll-mods"),
    );
    // The list ends at the scrollbar; its rows end 12 px before it.
    assert_eq!(field.left(), rows.left());
    assert_eq!(rows.right() - field.right(), px(12.));
    let _ = std::fs::remove_dir_all(root);
}
