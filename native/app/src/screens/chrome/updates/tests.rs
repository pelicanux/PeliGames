use super::*;
use crate::screens::chrome::Modal;
use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};
use std::path::PathBuf;

/// The backend of every other interface test: no answer and no network.
pub(super) struct Offline;
impl Backend for Offline {
    fn recent(&self) -> Option<UpdateInfo> {
        None
    }
    fn check(&self) -> Result<UpdateInfo, String> {
        Err("network".into())
    }
    fn download(
        &self,
        _: u64,
        _: &AtomicBool,
        _: &(dyn Fn(Progress) + Sync),
    ) -> Result<Downloaded, String> {
        Err("network".into())
    }
    fn install(&self, _: &Downloaded) -> Result<(), String> {
        Err("manualInstall".into())
    }
}

impl Updater {
    pub(crate) fn offer_for_test(&mut self, info: UpdateInfo) {
        self.info = Some(info);
    }
}

/// Answers with what each test prepared and records what was asked.
#[derive(Default)]
struct Scripted {
    checks: Mutex<Vec<Result<UpdateInfo, String>>>,
    downloads: Mutex<Vec<Result<(), String>>>,
    installs: Mutex<Vec<Result<(), String>>>,
    asked: Mutex<Vec<String>>,
}
impl Scripted {
    fn ask(&self, request: String) {
        self.asked.lock().unwrap().push(request);
    }
    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }
}
impl Backend for Scripted {
    fn recent(&self) -> Option<UpdateInfo> {
        None
    }
    fn check(&self) -> Result<UpdateInfo, String> {
        self.ask("check".into());
        self.checks.lock().unwrap().remove(0)
    }
    fn download(
        &self,
        id: u64,
        _: &AtomicBool,
        _: &(dyn Fn(Progress) + Sync),
    ) -> Result<Downloaded, String> {
        self.ask(format!("download {id}"));
        self.downloads
            .lock()
            .unwrap()
            .remove(0)
            .map(|()| Downloaded {
                path: PathBuf::from("/nonexistent/PeliGames-99.0.0-1.x86_64.rpm"),
                sha256: String::new(),
            })
    }
    fn install(&self, package: &Downloaded) -> Result<(), String> {
        self.ask(format!("install {}", package.path.display()));
        self.installs.lock().unwrap().remove(0)
    }
}

fn offer(format: &str, appimage: bool) -> UpdateInfo {
    serde_json::from_value(serde_json::json!({
        "current": "0.6.0", "latest": "v99.0.0", "available": true, "notes": "Fixture release",
        "packages": [{
            "id": 7, "name": format!("PeliGames-99.0.0-1.x86_64{format}"), "size": 52_428_800,
            "browser_download_url": "https://example.invalid/package", "digest": null,
        }],
        "preferred": 7, "appimage": appimage, "format": format, "experimental": false,
    }))
    .unwrap()
}

struct Fixture<'a> {
    root: PathBuf,
    app: TestAppContext,
    shell: Entity<Shell>,
    updater: Entity<Updater>,
    backend: Arc<Scripted>,
    cx: &'a mut VisualTestContext,
}
impl Drop for Fixture<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}
impl<'a> Fixture<'a> {
    fn new(name: &str, cx: &'a mut TestAppContext) -> Self {
        let root =
            std::env::temp_dir().join(format!("peligames-upd1-ui-{name}-{}", std::process::id()));
        let services = DesktopServices::open(root.join("config")).unwrap();
        let app = cx.clone();
        let (shell, cx) =
            cx.add_window_view(|w, cx| Shell::new(services, root.join("home"), w, cx));
        cx.simulate_resize(size(px(1100.), px(900.)));
        cx.update(|w, _| w.activate_window());
        let updater = shell.read_with(cx, |shell, _| shell.launcher_updates.clone());
        let backend = Arc::new(Scripted::default());
        updater.update(cx, |updater, _| updater.backend = backend.clone());
        cx.run_until_parked();
        Self {
            root,
            app,
            shell,
            updater,
            backend,
            cx,
        }
    }
    fn offered(name: &str, info: UpdateInfo, cx: &'a mut TestAppContext) -> Self {
        let mut fixture = Self::new(name, cx);
        fixture.updater.update(fixture.cx, |updater, cx| {
            updater.info = Some(info);
            cx.notify();
        });
        fixture.click("update");
        assert!(fixture.open());
        fixture
    }
    fn settle(&mut self) {
        self.cx.update(|w, _| w.refresh());
        self.cx.run_until_parked();
    }
    fn click(&mut self, id: &'static str) {
        self.settle();
        let target = self.cx.debug_bounds(id).unwrap().center();
        self.cx.simulate_click(target, Modifiers::default());
        self.settle();
    }
    fn press(&mut self, key: &str) {
        self.cx.simulate_keystrokes(key);
        self.settle();
    }
    fn open(&mut self) -> bool {
        self.shell.read_with(self.cx, |shell, _| {
            shell.chrome_ui.modal == Some(Modal::Update)
        })
    }
    fn buttons(&mut self) -> Vec<(&'static str, bool)> {
        let (shell, updater) = (self.shell.clone(), self.updater.clone());
        self.cx.update(|_, cx| {
            let updater = updater.read(cx);
            shell
                .read(cx)
                .update_buttons(updater)
                .into_iter()
                .map(|button| (button.id, button.enabled))
                .collect()
        })
    }
    fn error(&mut self) -> Option<String> {
        self.updater
            .read_with(self.cx, |updater, _| updater.error.clone())
    }
    fn set(&mut self, operation: Operation) {
        self.updater.update(self.cx, |updater, cx| {
            updater.operation = operation;
            cx.notify();
        });
        self.settle();
    }
    /// Runs the wait that keeps a requested check visible.
    fn wait_for_feedback(&mut self) {
        self.cx.executor().advance_clock(FEEDBACK);
        self.settle();
    }
}

#[gpui::test]
fn the_offered_package_is_downloaded_confirmed_installed_and_restarted(cx: &mut TestAppContext) {
    let mut f = Fixture::offered("flow", offer(".rpm", false), cx);
    assert!(f.cx.debug_bounds("launcher-update-package").is_some());
    *f.backend.downloads.lock().unwrap() = vec![Ok(())];
    *f.backend.installs.lock().unwrap() = vec![Err("authCancelled".into()), Ok(())];
    f.click("update-download");
    assert_eq!(f.backend.asked(), ["download 7"]);
    assert_eq!(
        f.buttons(),
        [
            ("update-releases", true),
            ("update-dismiss", true),
            ("update-show", true),
            ("update-restart", true),
        ]
    );
    // Nothing is installed before the confirmation, which can be left in two ways.
    f.click("update-restart");
    f.click("update-later");
    f.click("update-restart");
    assert_eq!(
        f.buttons(),
        [("update-later", true), ("update-install", true)]
    );
    f.press("escape");
    assert!(f.open());
    assert!(f.backend.asked().is_empty());
    // A refused authorization keeps the package for another attempt.
    f.click("update-restart");
    f.click("update-install");
    let install = "install /nonexistent/PeliGames-99.0.0-1.x86_64.rpm";
    assert_eq!(f.backend.asked(), [install]);
    assert_eq!(f.error().as_deref(), Some("authCancelled"));
    assert!(f.cx.debug_bounds("launcher-update-error").is_some());
    assert!(!f.app.windows().is_empty());
    f.click("update-restart");
    let target = f.cx.debug_bounds("update-install").unwrap().center();
    f.cx.simulate_click(target, Modifiers::default());
    f.app.run_until_parked();
    assert_eq!(f.backend.asked(), [install]);
    assert!(f.app.windows().is_empty());
}

#[gpui::test]
fn a_failed_download_can_be_repeated_and_a_cancelled_one_is_not_an_error(cx: &mut TestAppContext) {
    let mut f = Fixture::offered("failures", offer(".deb", false), cx);
    *f.backend.downloads.lock().unwrap() =
        vec![Err("checksum".into()), Err("cancelled".into()), Ok(())];
    f.click("update-download");
    assert_eq!(f.error().as_deref(), Some("checksum"));
    f.click("update-download");
    assert_eq!(f.error(), None);
    assert!(f.buttons().contains(&("update-download", true)));
    f.click("update-download");
    assert!(f.buttons().contains(&("update-restart", true)));
    f.press("escape");
    assert!(!f.open());
}

#[gpui::test]
fn a_running_operation_holds_the_dialog_and_only_the_download_can_be_cancelled(
    cx: &mut TestAppContext,
) {
    let mut f = Fixture::offered("busy", offer(".rpm", false), cx);
    f.set(Operation::Downloading(Progress {
        percent: 42,
        bytes_per_second: 3_400_000.,
        received: 42,
        total: 100,
    }));
    assert!(f.cx.debug_bounds("launcher-update-progress").is_some());
    let tag = f.cx.debug_bounds("titlebar-tag").unwrap();
    for part in ["launcher-download-ring", "launcher-download-speed"] {
        let part = f.cx.debug_bounds(part).unwrap();
        assert!(tag.contains(&part.origin) && tag.contains(&part.bottom_right()));
    }
    assert_eq!(
        f.buttons(),
        [
            ("update-releases", false),
            ("update-dismiss", false),
            ("update-cancel", true),
        ]
    );
    f.press("escape");
    f.click("chrome-close");
    assert!(f.open());
    f.click("update-cancel");
    let cancelled = f
        .updater
        .read_with(f.cx, |updater, _| updater.cancel.load(Ordering::Relaxed));
    assert!(cancelled);
    f.set(Operation::Installing);
    assert!(f.buttons().iter().all(|(_, enabled)| !enabled));
    f.press("escape");
    assert!(f.open());
    f.set(Operation::Idle);
    f.click("chrome-close");
    assert!(!f.open());
    assert!(f.backend.asked().is_empty());
}

#[gpui::test]
fn a_package_the_launcher_cannot_install_is_only_shown(cx: &mut TestAppContext) {
    let mut f = Fixture::offered("manual", offer(".appimage", false), cx);
    *f.backend.downloads.lock().unwrap() = vec![Ok(())];
    f.click("update-download");
    let buttons = f.buttons();
    assert!(buttons.contains(&("update-show", true)));
    assert!(!buttons.iter().any(|(id, _)| *id == "update-restart"));
    // Without a package there is nothing to download.
    f.updater.update(f.cx, |updater, _| {
        updater.downloaded = None;
        updater.info.as_mut().unwrap().packages.clear();
    });
    assert!(!f.buttons().iter().any(|(id, _)| *id == "update-download"));
}

#[gpui::test]
fn the_title_bar_checks_and_then_opens_what_it_found(cx: &mut TestAppContext) {
    let mut f = Fixture::new("title-bar", cx);
    let mut same = offer(".rpm", false);
    same.available = false;
    *f.backend.checks.lock().unwrap() =
        vec![Err("rateLimit".into()), Ok(same), Ok(offer(".rpm", false))];
    let status = |f: &mut Fixture| f.updater.read_with(f.cx, |updater, _| updater.status());
    assert_eq!(status(&mut f), Status::NotChecked);
    for expected in [Status::Failed, Status::Current, Status::Available] {
        f.click("update");
        assert_eq!(status(&mut f), Status::Checking);
        f.wait_for_feedback();
        assert_eq!(status(&mut f), expected);
        assert!(!f.open());
    }
    assert_eq!(f.backend.asked(), ["check", "check", "check"]);
    let notified = f.shell.read_with(f.cx, |shell, _| {
        let notices = &shell.chrome_ui.store.items;
        notices
            .iter()
            .any(|n| n.target == "launcher" && n.version == "v99.0.0")
    });
    assert!(notified);
    f.click("update");
    assert!(f.open());
    assert!(f.backend.asked().is_empty());
}

#[gpui::test]
fn changing_the_update_channel_checks_again(cx: &mut TestAppContext) {
    let mut f = Fixture::new("channel", cx);
    *f.backend.checks.lock().unwrap() = vec![Ok(offer(".rpm", false))];
    f.shell.update(f.cx, |shell, cx| {
        shell.route = crate::navigation::Route::Settings;
        shell.settings_page = crate::navigation::SettingsPage::Tools;
        cx.notify();
    });
    f.click("maintenance-channel");
    f.wait_for_feedback();
    assert_eq!(f.backend.asked(), ["check"]);
    assert!(f.updater.read_with(f.cx, |updater, _| updater.available()));
}

#[test]
fn speeds_are_short_and_follow_the_language() {
    assert_eq!(speed(0., "pt-BR"), "0 B/s");
    assert_eq!(speed(999., "en"), "999 B/s");
    assert_eq!(speed(3_440_000., "pt-BR"), "3,4 MB/s");
    assert_eq!(speed(3_440_000., "en"), "3.4 MB/s");
    assert_eq!(speed(2_000., "pt-BR"), "2 KB/s");
    assert_eq!(speed(f64::NAN, "en"), "0 B/s");
}

#[gpui::test]
fn every_failure_has_a_text_in_both_languages(cx: &mut TestAppContext) {
    let f = Fixture::new("texts", cx);
    let shell = f.shell.clone();
    f.cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            for language in ["pt-BR", "en"] {
                shell.i18n = Translations::new(language);
                let network = shell.update_error_text("network");
                assert_eq!(shell.update_error_text("unexpected"), network);
                for code in dialog::ERRORS {
                    assert_ne!(shell.update_error_text(code), code);
                }
                let detailed = shell.update_error_text("download|/folder: full");
                assert!(detailed.ends_with("\n/folder: full"), "{detailed}");
            }
        });
    });
}
