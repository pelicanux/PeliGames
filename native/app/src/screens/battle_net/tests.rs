use super::*;
use crate::navigation::Route;
use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};
use std::path::PathBuf;

/// The backend of every other interface test: nothing installed and no network.
pub(super) struct Offline;
impl Backend for Offline {
    fn installed(&self) -> Option<Installed> {
        None
    }
    fn check(&self, _: Option<&Installed>) -> Result<UpdateInfo, String> {
        Err("network".into())
    }
    fn install(
        &self,
        _: u64,
        _: &AtomicBool,
        _: &(dyn Fn(Progress) + Sync),
        _: &dyn Fn(),
    ) -> Result<(), String> {
        Err("network".into())
    }
    fn open(&self, _: &Path) -> Result<(), String> {
        Err("missing".into())
    }
}

/// A system where the client can be installed.
#[derive(Default)]
struct System {
    installed: Mutex<Option<String>>,
    /// The latest release has a package for it.
    packaged: bool,
    refused: Mutex<bool>,
    opened: Mutex<Vec<PathBuf>>,
}
impl Backend for System {
    fn installed(&self) -> Option<Installed> {
        let version = self.installed.lock().unwrap().clone()?;
        Some(Installed { program: "/usr/bin/openbattlenet".into(), version: Some(version) })
    }
    fn check(&self, installed: Option<&Installed>) -> Result<UpdateInfo, String> {
        let version = installed.and_then(|installed| installed.version.clone());
        let package = Package {
            id: 7,
            name: "openbattlenet-0.1.1-1.fc44.x86_64.rpm".into(),
            size: 100,
            browser_download_url: String::new(),
            digest: None,
        };
        Ok(UpdateInfo {
            current: String::new(),
            latest: Some("v0.1.1".into()),
            available: version.as_deref() != Some("0.1.1"),
            notes: String::new(),
            packages: self.packaged.then_some(package).into_iter().collect(),
            preferred: None,
            appimage: false,
            format: ".rpm".into(),
            experimental: false,
        })
    }
    fn install(
        &self,
        id: u64,
        _: &AtomicBool,
        emit: &(dyn Fn(Progress) + Sync),
        installing: &dyn Fn(),
    ) -> Result<(), String> {
        assert_eq!(id, 7);
        emit(Progress { percent: 100, received: 100, total: 100, ..Progress::default() });
        installing();
        if std::mem::take(&mut *self.refused.lock().unwrap()) {
            return Err("authCancelled".into());
        }
        *self.installed.lock().unwrap() = Some("0.1.1".into());
        Ok(())
    }
    fn open(&self, program: &Path) -> Result<(), String> {
        self.opened.lock().unwrap().push(program.into());
        Ok(())
    }
}

/// Removed when the test ends.
struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("peligames-battle-net-{}-{count}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The dialog, already at Battle.net.
fn choice<'a>(
    root: &Path,
    system: Arc<System>,
    cx: &'a mut TestAppContext,
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    let services = DesktopServices::open(root.join("config")).unwrap();
    let (shell, cx) =
        cx.add_window_view(|window, cx| Shell::new(services, root.join("home"), window, cx));
    cx.update(|window, _| window.activate_window());
    cx.simulate_resize(size(px(1100.), px(760.)));
    shell.update(cx, |shell, cx| {
        shell.preferences.reduce_motion = true;
        shell.battle_net.update(cx, |state, _| state.backend = system);
        shell.navigate(Route::Install, cx);
    });
    cx.run_until_parked();
    click("launcher-battle-net", cx);
    (shell, cx)
}

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector}"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

fn status(shell: &Entity<Shell>, cx: &VisualTestContext) -> String {
    shell.read_with(cx, |shell, cx| {
        let text = |key: &str| key.to_owned();
        shell.battle_net.read(cx).status(&text)
    })
}

#[gpui::test]
fn the_native_client_is_installed_and_then_opened(cx: &mut TestAppContext) {
    let root = Folder::new();
    let system = Arc::new(System { packaged: true, refused: Mutex::new(true), ..Default::default() });
    let (shell, cx) = choice(&root.0, system.clone(), cx);
    let dialog = cx.debug_bounds("battle-net-dialog").unwrap();
    let windows = cx.debug_bounds("battle-net-card-windows").unwrap();
    assert!(windows.bottom() < dialog.bottom(), "the dialog holds both cards");
    assert_eq!(status(&shell, cx), "notInstalled · version 0.1.1");

    click("battle-net-main", cx);
    assert!(cx.debug_bounds("battle-net-error").is_some(), "the password was refused");
    click("battle-net-main", cx);
    assert!(cx.debug_bounds("battle-net-error").is_none());
    assert_eq!(status(&shell, cx), "installed · 0.1.1 · latest");
    assert!(cx.debug_bounds("battle-net-update").is_none());

    click("battle-net-main", cx);
    assert_eq!(*system.opened.lock().unwrap(), [PathBuf::from("/usr/bin/openbattlenet")]);
    shell.read_with(cx, |shell, cx| assert!(!shell.choosing_battle_net(cx)));
}

#[gpui::test]
fn an_older_client_opens_and_can_be_updated(cx: &mut TestAppContext) {
    let root = Folder::new();
    let installed = Mutex::new(Some("0.1.0".into()));
    let (shell, cx) = choice(&root.0, Arc::new(System { packaged: true, installed, ..Default::default() }), cx);
    assert_eq!(status(&shell, cx), "installed · 0.1.0 · newVersion 0.1.1");
    click("battle-net-update", cx);
    assert_eq!(status(&shell, cx), "installed · 0.1.1 · latest");
}

#[gpui::test]
fn without_a_package_the_windows_version_is_still_there(cx: &mut TestAppContext) {
    let root = Folder::new();
    let (shell, cx) = choice(&root.0, Default::default(), cx);
    assert_eq!(status(&shell, cx), "noPackage");
    shell.read_with(cx, |shell, cx| {
        assert_eq!(shell.battle_net.read(cx).offer(), Offer::Project);
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("battle-net-dialog").is_none());
    shell.read_with(cx, |shell, _| assert!(shell.route == Route::Install, "only the dialog closes"));
    click("launcher-battle-net", cx);
    click("battle-net-windows", cx);
    assert!(cx.debug_bounds("launcher-wizard-dialog").is_some());
}
