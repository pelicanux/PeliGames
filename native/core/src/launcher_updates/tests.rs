use super::{test_support::*, *};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

const DOWNLOADS: &str = "https://example.invalid/download/";

fn offered(releases: &[serde_json::Value], current: &Current) -> UpdateInfo {
    select(&serde_json::to_vec(releases).unwrap(), current, DOWNLOADS).unwrap()
}

#[test]
fn filters_tags_channels_architecture_and_repository() {
    let bytes = br#"[{"tag_name":"addons","assets":[]},{"tag_name":"v0.5.6","body":"stable","assets":[]},{"tag_name":"v0.6.0-beta.1","prerelease":true,"assets":[]},{"tag_name":"v9.0.0","draft":true,"assets":[]}]"#;
    let mut launcher = current("0.5.5", ".rpm");
    let latest = |launcher: &Current| select(bytes, launcher, DOWNLOADS).unwrap().latest;
    assert_eq!(latest(&launcher).as_deref(), Some("v0.5.6"));
    launcher.experimental = true;
    assert_eq!(latest(&launcher).as_deref(), Some("v0.6.0-beta.1"));
    assert_eq!(
        select(b"oops", &launcher, DOWNLOADS).unwrap_err(),
        "invalidRelease"
    );
    assert!(!compatible("../PeliGames_amd64.rpm"));
}

#[test]
fn the_last_release_of_the_previous_interface_is_not_an_update() {
    // The workspace version, which the native launcher reports as its own.
    let mut launcher = current(env!("CARGO_PKG_VERSION"), ".rpm");
    for experimental in [false, true] {
        launcher.experimental = experimental;
        let info = offered(&[release(DOWNLOADS, "v0.5.5", b"old")], &launcher);
        assert_eq!(info.latest.as_deref(), Some("v0.5.5"));
        assert!(!info.available);
    }
}

#[test]
fn the_package_follows_the_format_of_the_installation() {
    let releases = [release(DOWNLOADS, "v99.0.0", b"new")];
    for (format, id) in [(".rpm", 1), (".appimage", 2), (".deb", 3)] {
        let info = offered(&releases, &current("0.6.0", format));
        assert!(info.available);
        assert_eq!(info.packages.len(), 1);
        assert_eq!(info.package().unwrap().id, id);
        assert!(info.installs_itself());
    }
    let unknown = offered(&releases, &current("0.6.0", ""));
    assert!(unknown.available && unknown.package().is_none() && !unknown.installs_itself());
    let mut elsewhere = releases.clone();
    elsewhere[0]["assets"][0]["browser_download_url"] = "https://example.com/PeliGames.rpm".into();
    assert!(
        offered(&elsewhere, &current("0.6.0", ".rpm"))
            .package()
            .is_none()
    );
}

#[test]
fn answers_of_the_server_become_codes() {
    let launcher = current("0.6.0", ".rpm");
    let answer = |reply| run(check(&repository(|_| reply, None), &launcher));
    assert_eq!(answer(Reply::Status(404)).unwrap().latest, None);
    assert_eq!(answer(Reply::Status(403)).unwrap_err(), "rateLimit");
    assert_eq!(answer(Reply::Status(429)).unwrap_err(), "rateLimit");
    assert_eq!(answer(Reply::Status(500)).unwrap_err(), "network");
    assert_eq!(
        answer(Reply::Body(b"<html>".to_vec())).unwrap_err(),
        "invalidRelease"
    );
}

/// Downloads package 1 of a server that publishes `v99.0.0` with `expected` content.
fn fetch(
    folder: &std::path::Path,
    expected: &[u8],
    reply: Reply,
    emit: &(dyn Fn(Progress) + Sync),
) -> Result<Downloaded, String> {
    let server = repository(
        |downloads| list(&[release(downloads, "v99.0.0", expected)]),
        Some(reply),
    );
    let never = AtomicBool::new(false);
    run(download(
        &server,
        &current("0.6.0", ".rpm"),
        1,
        folder,
        &never,
        emit,
    ))
}

fn files(folder: &std::path::Path) -> usize {
    std::fs::read_dir(folder).map_or(0, Iterator::count)
}

#[test]
fn a_download_reports_its_progress_and_keeps_the_published_name() {
    let folder = Folder::new("download");
    let content = vec![7u8; 300_000];
    let steps = Mutex::new(vec![]);
    let package = fetch(&folder, &content, Reply::Body(content.clone()), &|step| {
        steps.lock().unwrap().push(step);
    })
    .unwrap();
    let name = format!("PeliGames-99.0.0-1.{}.rpm", std::env::consts::ARCH);
    assert_eq!(package.path, folder.join(name));
    assert_eq!(std::fs::read(&package.path).unwrap(), content);
    package.verify().unwrap();
    assert_eq!(files(&folder), 1);
    let steps = steps.into_inner().unwrap();
    assert_eq!((steps[0].received, steps[0].total), (0, 300_000));
    let last = steps.last().unwrap();
    assert_eq!((last.percent, last.received), (100, 300_000));
    assert!(last.bytes_per_second > 0.);
}

#[test]
fn an_interrupted_download_is_discarded_and_the_next_one_starts_over() {
    let folder = Folder::new("interrupted");
    let content = vec![7u8; 100_000];
    // Left by a launcher that was closed while downloading.
    let name = format!("PeliGames-99.0.0-1.{}.rpm.part", std::env::consts::ARCH);
    std::fs::write(folder.join(name), "partial").unwrap();
    let interrupted = Reply::Interrupted(content.clone());
    assert_eq!(
        fetch(&folder, &content, interrupted, &|_| {}).unwrap_err(),
        "network"
    );
    assert_eq!(files(&folder), 0);
    let package = fetch(&folder, &content, Reply::Body(content.clone()), &|_| {}).unwrap();
    assert_eq!(std::fs::read(package.path).unwrap(), content);
}

#[test]
fn content_that_differs_from_the_published_one_is_discarded() {
    let folder = Folder::new("digest");
    for wrong in [&b"changed!"[..], b"too long for it", b"short"] {
        let reply = Reply::Body(wrong.to_vec());
        assert_eq!(
            fetch(&folder, b"expected", reply, &|_| {}).unwrap_err(),
            "checksum"
        );
        assert_eq!(files(&folder), 0);
    }
    assert_eq!(
        fetch(&folder, b"expected", Reply::Status(404), &|_| {}).unwrap_err(),
        "network"
    );
}

#[test]
fn a_package_that_cannot_be_verified_or_offered_is_not_downloaded() {
    let folder = Folder::new("refused");
    let never = AtomicBool::new(false);
    let refused = |change: fn(&mut serde_json::Value), version: &str, id: u64| {
        let server = repository(
            |downloads| {
                let mut published = release(downloads, "v99.0.0", b"new");
                change(&mut published);
                list(&[published])
            },
            Some(Reply::Body(b"new".to_vec())),
        );
        let launcher = current(version, ".rpm");
        run(download(&server, &launcher, id, &folder, &never, &|_| {})).unwrap_err()
    };
    let no_digest = |release: &mut serde_json::Value| {
        release["assets"][0]["digest"] = serde_json::Value::Null;
    };
    assert_eq!(refused(no_digest, "0.6.0", 1), "checksumMissing");
    let bad_digest = |release: &mut serde_json::Value| {
        release["assets"][0]["digest"] = "sha256:123".into();
    };
    assert_eq!(refused(bad_digest, "0.6.0", 1), "checksumMissing");
    // The DEB of the same release, and a package that does not exist.
    assert_eq!(refused(|_| {}, "0.6.0", 3), "noPackage");
    assert_eq!(refused(|_| {}, "0.6.0", 42), "noPackage");
    assert_eq!(refused(|_| {}, "99.0.0", 1), "upToDate");
    assert_eq!(
        refused(|release| release["draft"] = true.into(), "0.6.0", 1),
        "noRelease"
    );
    assert_eq!(files(&folder), 0);
}

#[test]
fn cancelling_stops_a_stalled_download_and_removes_its_file() {
    let folder = Folder::new("cancel");
    let content = vec![7u8; 100_000];
    let server = repository(
        |downloads| list(&[release(downloads, "v99.0.0", &content)]),
        Some(Reply::Stalled(content.clone())),
    );
    let cancel = AtomicBool::new(false);
    let started = std::time::Instant::now();
    let result = run(download(
        &server,
        &current("0.6.0", ".rpm"),
        1,
        &folder,
        &cancel,
        // Cancelled as soon as the transfer begins.
        &|_| cancel.store(true, Ordering::Relaxed),
    ));
    assert_eq!(result.unwrap_err(), "cancelled");
    assert!(started.elapsed() < Duration::from_secs(10));
    assert_eq!(files(&folder), 0);
}
