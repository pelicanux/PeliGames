mod addon_nav;
mod i18n;
mod navigation;
mod scene_bridge;
mod screens;
mod state;
mod widgets;
use gpui::{prelude::*, *};
use peligames_desktop::{DesktopServices, profile::DesktopProfile};
use state::Shell;
fn main() -> anyhow::Result<()> {
    if let Some(result) =
        peligames_desktop::monitoring::run_helper(&std::env::args().collect::<Vec<_>>())
    {
        std::process::exit(result);
    }
    if std::env::args().nth(1).as_deref() == Some("--peligames-gpui-reset") {
        anyhow::bail!("Whole-profile reset is no longer supported. Use Settings in PeliGames.");
    }
    if let Some(code) =
        peligames_desktop::storage::run_root_helper(&std::env::args().collect::<Vec<_>>())
    {
        std::process::exit(code);
    }
    // Before GPUI starts its worker threads: initialize `~/.config/PeliGames` and pending recovery.
    peligames_desktop::matrix::choose_tls_backend();
    let profile = DesktopProfile::open().map_err(anyhow::Error::msg)?;
    install_panic_logger(&profile.config);
    let services = DesktopServices::open(profile.config).map_err(anyhow::Error::msg)?;
    services.log_startup();
    if peligames_desktop::launch_request::run(&services,&profile.home,&std::env::args().collect::<Vec<_>>()).map_err(anyhow::Error::msg)? {return Ok(());}
    let shutdown_services = services.clone();
    Application::new()
        .with_assets(widgets::icons::Assets)
        .run(move |cx| {
            widgets::input::init(cx);
            if let Err(error) = cx.text_system().add_fonts(vec![
                std::borrow::Cow::Borrowed(include_bytes!(
                    "../../../public/fonts/jersey-10/Jersey10-Regular.ttf"
                )),
                std::borrow::Cow::Borrowed(include_bytes!(
                    "../../../public/fonts/inter/InterWeb-Regular.ttf"
                )),
                std::borrow::Cow::Borrowed(include_bytes!(
                    "../../../public/fonts/inter/InterWeb-Medium.ttf"
                )),
                std::borrow::Cow::Borrowed(include_bytes!(
                    "../../../public/fonts/inter/InterWeb-SemiBold.ttf"
                )),
                std::borrow::Cow::Borrowed(include_bytes!(
                    "../../../public/fonts/inter/InterWeb-Bold.ttf"
                )),
            ]) {
                eprintln!("Fontes embutidas: {error}");
            }
            let bounds = Bounds::centered(None, size(px(1200.), px(820.)), cx);
            let result = cx.open_window(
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
                        shell
                    })
                },
            );
            if let Err(e) = result {
                eprintln!("Não foi possível abrir a interface GPUI: {e}");
                cx.quit();
            }
            cx.activate(true);
            cx.on_window_closed(move |cx| {
                if cx.windows().is_empty() {
                    shutdown_services.matrix_stop_shortcuts();
                    shutdown_services.matrix_stop_call_blocking();
                    cx.quit();
                }
            })
            .detach();
        });
    Ok(())
}

fn install_panic_logger(config_dir: &std::path::Path) {
    let panic_root = config_dir.to_path_buf();
    let log_path = config_dir.join("logs/native-panic.log");
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        peligames_desktop::maintenance::append_launcher_log(
            &panic_root,
            "ERROR",
            &format!("Falha crítica (panic): {info}"),
        );
        if let Some(parent) = log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let bt = std::backtrace::Backtrace::force_capture();
        let entry = format!("{info}\n{bt}\n---\n");
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .and_then(|mut file| std::io::Write::write_all(&mut file, entry.as_bytes()));
        previous(info);
    }));
}

#[cfg(all(test, feature = "ui-tests"))]
mod ui_tests;
