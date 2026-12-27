use super::{MainWindow, end_with_main_window};
use gpui::{AnyWindowHandle, AppContext, EmptyView, TestAppContext};

fn window(cx: &mut TestAppContext) -> AnyWindowHandle {
    cx.add_window(|_, _| EmptyView).into()
}

fn set_main(window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_global(MainWindow {
            window,
            services: None,
        })
    });
}

fn close(window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
}

#[gpui::test]
fn closing_the_launcher_closes_the_log_windows_it_opened(cx: &mut TestAppContext) {
    cx.update(end_with_main_window);
    let (launcher, first, _second) = (window(cx), window(cx), window(cx));
    set_main(launcher, cx);
    close(first, cx);
    assert_eq!(cx.windows().len(), 2);
    close(launcher, cx);
    assert!(cx.windows().is_empty(), "a log window kept the process alive");
}

#[gpui::test]
fn the_notice_can_close_after_the_launcher_takes_its_place(cx: &mut TestAppContext) {
    cx.update(end_with_main_window);
    let notice = window(cx);
    set_main(notice, cx);
    let (launcher, logs) = (window(cx), window(cx));
    set_main(launcher, cx);
    close(notice, cx);
    assert!(cx.windows() == [launcher, logs]);
}
