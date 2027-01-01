mod addon_nav;
mod cover_label;
mod i18n;
mod memory;
mod navigation;
mod open_requests;
mod pelinstall;
mod scene_bridge;
mod screens;
mod startup;
mod state;
mod theme_effects;
mod widgets;
mod window_identity;

fn main() {
    peligames_desktop::process_identity::name_process(window_identity::PROCESS);
    memory::return_large_blocks();
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = peligames_desktop::monitoring::run_helper(&args) {
        std::process::exit(code);
    }
    if let Some(code) = peligames_desktop::storage::run_root_helper(&args) {
        std::process::exit(code);
    }
    // Before GPUI starts its worker threads: profile ownership, recovery and migrations.
    peligames_desktop::matrix::choose_tls_backend();
    startup::run(peligames_desktop::startup::open(&args));
}

#[cfg(all(test, feature = "ui-tests"))]
mod ui_tests;

#[cfg(all(test, feature = "ui-tests", target_os = "linux"))]
mod drawing_cost;
