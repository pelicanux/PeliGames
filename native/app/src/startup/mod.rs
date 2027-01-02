//! Opens the window that matches how the launcher started.
mod notice_window;

use crate::{
    screens::window_size,
    state::Shell,
    widgets::{self, theme},
    window_identity,
};
use gpui::{prelude::*, *};
use notice_window::NoticeWindow;
use peligames_desktop::{
    DesktopServices,
    startup::{Blocked, Launcher, Opening},
};

/// The window this process lives for. Others, such as game logs, close together with it.
struct MainWindow {
    window: AnyWindowHandle,
    /// Stopped together with the launcher; a notice loads none.
    services: Option<DesktopServices>,
}
impl Global for MainWindow {}

pub fn run(opening: Opening) {
    if matches!(opening, Opening::Done) {
        return;
    }
    if matches!(opening, Opening::Launcher(_)) {
        peligames_desktop::process_identity::join_application(window_identity::LAUNCHER);
    }
    Application::new()
        .with_assets(widgets::icons::Assets)
        .run(move |cx| {
            widgets::input::init(cx);
            load_fonts(cx);
            end_with_main_window(cx);
            present(opening, cx);
            cx.activate(true);
        });
}

/// An auxiliary window never keeps the profile taken by a launcher that can no longer be reached.
fn end_with_main_window(cx: &mut App) {
    cx.on_window_closed(|cx| {
        let open = cx.windows();
        let services = match cx.try_global::<MainWindow>() {
            Some(main) if open.contains(&main.window) => return,
            Some(main) => main.services.clone(),
            None => None,
        };
        for window in open {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
        if let Some(services) = services {
            services.matrix_stop_shortcuts();
            services.matrix_stop_call_blocking();
        }
        cx.quit();
    })
    .detach();
}

/// Opens the next main window. The previous one, if any, may close from here on.
fn present(opening: Opening, cx: &mut App) {
    let (services, result) = match opening {
        Opening::Done => return,
        Opening::Launcher(launcher) => {
            let services = launcher.services.clone();
            (Some(services), open_launcher(*launcher, cx))
        }
        Opening::Installer(installer) => (None, crate::pelinstall::open(*installer, cx)),
        Opening::Blocked(blocked) => (None, open_notice(blocked, cx)),
    };
    match result {
        Ok(window) => cx.set_global(MainWindow { window, services }),
        Err(error) => {
            eprintln!("Não foi possível abrir a interface GPUI: {error}");
            cx.quit();
        }
    }
}

fn open_launcher(launcher: Launcher, cx: &mut App) -> anyhow::Result<AnyWindowHandle> {
    // An unreadable file is reported by the launcher itself.
    let preferences = launcher.services.preferences().unwrap_or_default();
    let bounds = window_size::opening(&preferences.window_size, cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(bounds),
            titlebar: None,
            window_decorations: Some(WindowDecorations::Client),
            app_id: Some(window_identity::LAUNCHER.into()),
            window_min_size: Some(window_size::LEAST),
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
                let closing = cx.weak_entity();
                window.on_window_should_close(cx, move |_, cx| {
                    closing.update(cx, |shell, cx| shell.may_close(cx)).unwrap_or(true)
                });
                shell.follow_window_size(window, cx);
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
                let full_screen = shell.preferences.welcome_completed
                    && (requests.starts_full_screen()
                        || shell.preferences.full_screen.at_start && !requests.starts_with_game());
                shell.greet(full_screen || requests.starts_with_game(), cx);
                if full_screen {
                    cx.defer_in(window, Shell::enter_full_screen);
                }
                shell.begin_achievements(cx);
                shell.serve_open_requests(requests, window, cx);
                shell
            })
        },
    )
    .map(Into::into)
}

fn open_notice(blocked: Blocked, cx: &mut App) -> anyhow::Result<AnyWindowHandle> {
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
            app_id: Some(window_identity::LAUNCHER.into()),
            ..Default::default()
        },
        move |window, cx| {
            window.set_window_title("PeliGames");
            cx.new(|cx| NoticeWindow::new(blocked, &preferences, window, cx))
        },
    )
    .map(Into::into)
}

pub(crate) fn load_fonts(cx: &App) {
    if let Err(error) = cx.text_system().add_fonts(vec![
        std::borrow::Cow::Borrowed(include_bytes!(
            "../../assets/fonts/jersey-10/Jersey10-Regular.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "../../assets/fonts/inter/InterWeb-Regular.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "../../assets/fonts/inter/InterWeb-Medium.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "../../assets/fonts/inter/InterWeb-SemiBold.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "../../assets/fonts/inter/InterWeb-Bold.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "../../assets/fonts/oxanium/Oxanium-SemiBold.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "../../assets/fonts/oxanium/Oxanium-Title.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "../../assets/fonts/oxanium/Oxanium-Bold.ttf"
        )),
        std::borrow::Cow::Borrowed(include_bytes!(
            "../../assets/fonts/twemoji/TwemojiMozilla.ttf"
        )),
    ]) {
        eprintln!("Fontes embutidas: {error}");
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests;
