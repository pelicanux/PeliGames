//! What system monitors read to tell which program a process belongs to: the name of the process,
//! and the systemd unit it is in, whose name holds the one of the menu entry.
use zbus::{blocking::Connection, zvariant::Value};

/// Without this the process is called after the file that started it, which in an AppImage is
/// `AppRun`. Call it before other threads start: they take the name of this one.
pub fn name_process(name: &std::ffi::CStr) {
    // SAFETY: the name ends with a zero, and the system only copies it.
    unsafe { libc::prctl(libc::PR_SET_NAME, name.as_ptr()) };
}

/// Menus start each program in a unit named after its entry. Who opens the file itself, or uses a
/// terminal, gets another name or is counted as the terminal: then the process moves to a unit of
/// its own. `entry` is the name of the `.desktop` file, without hyphens, which divide the parts.
pub fn join_application(entry: &'static str) {
    let Ok(group) = std::fs::read_to_string("/proc/self/cgroup") else { return };
    let steam = ["SteamAppId", "SteamGameId"].iter().any(|key| std::env::var_os(key).is_some());
    if !moves(&group, entry, steam) {
        return;
    }
    // Apart, because the window does not wait for it.
    std::thread::spawn(move || {
        if let Err(error) = start_scope(entry, std::process::id()) {
            eprintln!("O sistema não separou o PeliGames como aplicativo: {error}");
        }
    });
}

/// Steam keeps what it opens with itself, and the group of a container cannot be changed.
fn moves(group: &str, entry: &str, steam: bool) -> bool {
    let unit = group.trim_end().rsplit('/').next().unwrap_or_default();
    let ours = unit
        .strip_prefix("app-")
        .and_then(|unit| unit.strip_prefix(entry))
        .is_some_and(|rest| rest.starts_with(['@', '-', '.']));
    group.contains("/user@") && !steam && !ours
}

fn start_scope(entry: &str, process: u32) -> zbus::Result<()> {
    let properties = [
        ("Description", Value::from(entry)),
        ("PIDs", Value::from(vec![process])),
        ("Slice", Value::from("app.slice")),
        ("CollectMode", Value::from("inactive-or-failed")),
    ];
    let auxiliary: [(&str, Vec<(&str, Value<'_>)>); 0] = [];
    Connection::session()?.call_method(
        Some("org.freedesktop.systemd1"),
        "/org/freedesktop/systemd1",
        Some("org.freedesktop.systemd1.Manager"),
        "StartTransientUnit",
        &(
            format!("app-{entry}-{process}.scope"),
            "fail",
            properties.as_slice(),
            auxiliary.as_slice(),
        ),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const APPS: &str = "0::/user.slice/user-1000.slice/user@1000.service/app.slice/";

    fn leaves(unit: &str) -> bool {
        moves(&format!("{APPS}{unit}\n"), "PeliGames", false)
    }

    #[test]
    fn who_came_from_the_menu_stays() {
        assert!(!leaves("app-PeliGames@85699813b8e647b6.service"));
        assert!(!leaves("app-PeliGames-4242.scope"));
    }

    #[test]
    fn a_terminal_or_the_file_itself_are_left() {
        assert!(leaves("app-Alacritty@6618f5a422c9467e.service"));
        assert!(leaves(r"app-PeliGames\x2dx86_64.AppImage@6618f5a4.service"));
    }

    #[test]
    fn steam_and_containers_keep_it() {
        assert!(!moves(&format!("{APPS}app-steam@autostart.service"), "PeliGames", true));
        assert!(!moves("0::/\n", "PeliGames", false));
    }

    #[test]
    fn the_process_takes_the_name() {
        std::thread::spawn(|| {
            name_process(c"PeliGames");
            let own = std::fs::read_to_string("/proc/thread-self/comm").unwrap();
            assert_eq!(own.trim(), "PeliGames");
        })
        .join()
        .unwrap();
    }
}
