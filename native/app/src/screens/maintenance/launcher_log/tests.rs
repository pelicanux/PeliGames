//! The launcher log dialog with more lines than fit.
use crate::state::Shell;
use gpui::{Modifiers, MouseButton, TestAppContext, point, px, size};

#[gpui::test]
fn the_log_is_copied_and_its_scrollbar_can_be_dragged(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!("peligames-launcher-log-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let host = peligames_desktop::DesktopServices::open(root.join(".config/PeliGames")).unwrap();
    let text: String = (0..600).map(|n| format!("[INFO] line {n}\n")).collect();
    let path = host.launcher_log_path();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, &text).unwrap();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host.clone(), root.clone(), w, cx));
    cx.update(|w, _| w.activate_window());
    cx.simulate_resize(size(px(1100.), px(900.)));
    view.update(cx, |s, cx| {
        s.preferences.reduce_motion = true;
        s.open_launcher_log(cx);
    });
    cx.run_until_parked();
    cx.update(|w, _| w.refresh());
    cx.run_until_parked();

    let copy = cx.debug_bounds("log-copy").expect("the copy button is shown");
    cx.simulate_mouse_move(copy.center(), None, Modifiers::default());
    cx.simulate_click(copy.center(), Modifiers::default());
    cx.run_until_parked();
    // The launcher adds its own lines after the ones written here.
    let copied = cx.read_from_clipboard().and_then(|item| item.text()).unwrap_or_default();
    assert!(copied.starts_with(&text), "the whole log is copied");

    let bar = cx.debug_bounds("launcher-log-scrollbar").expect("the scrollbar is shown");
    let (_, _, top, height) = cx
        .update(|_, cx| view.read(cx).maintenance.log.scroll.geometry())
        .expect("the log is taller than its box");
    let thumb = point(bar.center().x, bar.top() + px(top + height / 2.));
    cx.simulate_mouse_move(thumb, None, Modifiers::default());
    cx.simulate_mouse_down(thumb, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| assert!(view.read(cx).maintenance.log.scroll.drag.is_some(), "the thumb takes the press"));
    let lower = point(thumb.x, thumb.y + px(80.));
    cx.simulate_mouse_move(lower, Some(MouseButton::Left), Modifiers::default());
    cx.simulate_mouse_up(lower, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| {
        let log = &view.read(cx).maintenance.log;
        assert!(log.scroll.scroll.offset().y < px(-100.), "the log moved with the thumb");
        assert!(log.scroll.drag.is_none() && log.open);
    });
    std::fs::remove_dir_all(root).unwrap();
}
