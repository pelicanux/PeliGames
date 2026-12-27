//! Opens the window that matches how the launcher started.
mod notice_window;

use crate::{
    state::Shell,
    widgets::{self, theme},
};
use gpui::{prelude::*, *};
use notice_window::NoticeWindow;
use peligames_desktop::{
    DesktopServices,
    startup::{Blocked, Launcher, Opening},
};

/// Services to close together with the last window.
struct Running(DesktopServices);
impl Global for Running {}

pub fn run(opening: Opening) {
    if matches!(opening, Opening::Done) {
        return;
    }
    Application::new()
        .with_assets(widgets::icons::Assets)
        .run(move |cx| {
            widgets::input::init(cx);
            load_fonts(cx);
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    if let Some(Running(services)) = cx.try_global::<Running>() {
                        services.matrix_stop_shortcuts();
                        services.matrix_stop_call_blocking();
                    }
                    cx.quit();
                }
            })
            .detach();
            present(opening, cx);
            cx.activate(true);
        });
}

fn present(opening: Opening, cx: &mut App) {
    let result = match opening {
        Opening::Done => return,
        Opening::Launcher(launcher) => open_launcher(*launcher, cx),
        Opening::Blocked(blocked) => open_notice(blocked, cx),
    };
    if let Err(error) = result {
        eprintln!("Não foi possível abrir a interface GPUI: {error}");
        cx.quit();
    }
}

fn open_launcher(launcher: Launcher, cx: &mut App) -> anyhow::Result<()> {
    cx.set_global(Running(launcher.services.clone()));
    let bounds = Bounds::centered(None, size(px(1200.), px(820.)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            window_decorations: Some(WindowDecorations::Client),
            window_min_size: Some(size(px(960.), px(640.))),
            ..Default::default()
        },
        move |window, cx| {
            window.set_window_title("PeliGames");
            cx.new(|cx| {
                let Launcher {
                    profile,
                    services,
                    requests,
                    notes,
                } = launcher;
                let mut shell = Shell::new(services, profile.home, window, cx);
                shell.library_sources = profile.library_sources;
                shell.ensure_execution_poller(cx);
                shell.preload_addon_overview(cx);
                shell._subscriptions.push(cx.observe_window_activation(
                    window,
                    |shell, window, cx| {
                        if window.is_window_active() {
                            shell.ensure_execution_poller(cx);
                            if shell.library_runtime.loaded {
                                shell.refresh_library_on_focus(cx);
                            }
                        } else {
                            shell.sidebar_hover = false;
                            cx.notify();
                        }
                    },
                ));
                shell.show_startup_notes(notes, window, cx);
                shell.serve_open_requests(requests, window, cx);
                shell
            })
        },
    )
    .map(drop)
}

fn open_notice(blocked: Blocked, cx: &mut App) -> anyhow::Result<()> {
    // Only reads the settings; without a readable profile the defaults still show the reason.
    let preferences = peligames_desktop::paths::launcher_root()
        .and_then(|root| peligames_desktop::preferences::read(&root))
        .unwrap_or_default();
    theme::install(&preferences, cx);
    let bounds = Bounds::centered(None, notice_window::SIZE, cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(notice_window::SIZE),
            is_resizable: false,
            titlebar: None,
            window_decorations: Some(WindowDecorations::Client),
            ..Default::default()
        },
        move |window, cx| {
            window.set_window_title("PeliGames");
            cx.new(|cx| NoticeWindow::new(blocked, &preferences, window, cx))
        },
    )
    .map(drop)
}

fn load_fonts(cx: &App) {
    if let Err(error) = cx.text_system().add_fonts(vec![
        std::borrow::Cow::Borrowed(include_bytes!(
            "../../../../public/fonts/jersey-10/Jersey10-Regular.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "../../../../public/fonts/inter/InterWeb-Regular.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "../../../../public/fonts/inter/InterWeb-Medium.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "../../../../public/fonts/inter/InterWeb-SemiBold.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "../../../../public/fonts/inter/InterWeb-Bold.ttf"
        )),
    ]) {
        eprintln!("Fontes embutidas: {error}");
    }
}
