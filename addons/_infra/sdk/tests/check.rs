//! What `peligames-addon check` says about packages that would not work in the launcher.
#![cfg(target_os = "linux")]
use peligames_addon_kit::{
    fixture,
    manifest::{Contribution, Manifest, Target},
};
use std::{
    fs,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

const VIEW: &str = r#"{"title":"Test","categories":[],"notice":null}"#;

fn manifest() -> Manifest {
    let mut manifest = fixture::manifest("broken");
    manifest.entrypoints.ui = Some("ui/index.native.json".into());
    manifest.contributions = vec![Contribution {
        target: Target::GameMods,
        route: "main".into(),
        title: "Test".into(),
        descriptions: Default::default(),
        reset_category: None,
    }];
    manifest.platforms = vec![format!("linux-{}", std::env::consts::ARCH)];
    manifest
}

/// A service that introduces itself and then answers `native.view` twice with `answer`.
fn service(answer: &str) -> String {
    format!(
        r#"#!/bin/sh
read -r line
echo '{{"jsonrpc":"2.0","id":1,"result":{{"host_api":1,"addon_id":"broken","addon_version":"0.1.0"}}}}'
read -r line
echo '{{"jsonrpc":"2.0","id":2,{answer}}}'
read -r line
echo '{{"jsonrpc":"2.0","id":3,{answer}}}'
read -r line
echo '{{"jsonrpc":"2.0","id":4,"result":null}}'
"#
    )
}

fn check(manifest: Manifest, service: &str) -> Result<String, String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let file = std::env::temp_dir().join(format!(
        "peligames-check-{}-{}.pg",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::write(&file, fixture::pack(manifest, service)).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_peligames-addon"))
        .arg("check")
        .arg(&file)
        .output()
        .unwrap();
    fs::remove_file(file).unwrap();
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap().trim_end().to_owned();
    if output.status.success() {
        Ok(text(output.stdout))
    } else {
        Err(text(output.stderr))
    }
}

#[test]
fn a_working_service_passes() {
    let result = check(manifest(), &service(&format!("\"result\":{VIEW}")));
    assert_eq!(
        result.unwrap(),
        "broken 0.1.0: ready to import (1 screen checked)"
    );
}

#[test]
fn each_mistake_of_a_service_has_its_own_explanation() {
    let screen = "Screen \"main\" (en): ";
    let control = r#""result":{"title":"","notice":null,"categories":[{"id":"main","label":"","icon":"","hint":"","enabled":true,"sections":[{"title":"","controls":[{"kind":"swich"}]}]}]}"#;
    for (script, expected) in [
        (
            "#!/bin/sh\necho Oops >&2\nexit 1\n".to_owned(),
            "the service ended before answering",
        ),
        ("not a program".to_owned(), "the service did not start"),
        (
            "#!/bin/sh\nread -r line\necho Starting\nread -r line\n".to_owned(),
            "the service wrote something else to its output",
        ),
        (
            service("").replace("\"broken\"", "\"another\""),
            "the service answered with another id or version",
        ),
        (
            service(r#""error":{"code":-32601,"message":"Unknown"}"#),
            "the service does not answer native.view",
        ),
        (
            service(r#""error":{"code":-32000,"message":"No settings"}"#),
            "the service answered with an error: No settings",
        ),
        (service(r#""result":null"#), "invalid view: "),
        (
            service(control),
            "categories[0].sections[0].controls[0] (swich): unknown variant",
        ),
    ] {
        let error = check(manifest(), &script).unwrap_err();
        assert!(
            error.contains(&format!("{screen}{expected}")),
            "{expected}\n{error}"
        );
    }
}

#[test]
fn what_the_service_prints_for_its_author_is_shown() {
    let error = check(manifest(), "#!/bin/sh\necho 'Oops, no file' >&2\nexit 1\n").unwrap_err();
    assert!(error.starts_with("Oops, no file\n"), "{error}");
}

#[test]
fn mistakes_in_the_manifest_are_told_before_anything_starts() {
    let refuse = |change: &dyn Fn(&mut Manifest)| {
        let mut manifest = manifest();
        change(&mut manifest);
        check(manifest, "#!/bin/sh\necho started >&2\n").unwrap_err()
    };
    for (error, expected) in [
        (
            refuse(&|m| m.host_version = ">=9.0.0".into()),
            "\"host_version\" is \">=9.0.0\"",
        ),
        (
            refuse(&|m| m.platforms = vec!["windows-x86_64".into()]),
            "The package is for windows-x86_64",
        ),
        (
            refuse(&|m| drop(m.dependencies.insert("other".into(), "1".into()))),
            "depends on other",
        ),
        (
            refuse(&|m| m.contributions.clear()),
            "\"contributions\" is empty",
        ),
        (
            refuse(&|m| m.entrypoints.ui = Some("ui/index.js".into())),
            "must be a .native.json file",
        ),
    ] {
        assert!(
            error.contains(expected) && !error.contains("started"),
            "{expected}\n{error}"
        );
    }
}

#[test]
fn files_prepared_by_another_build_are_packaged_and_checked() {
    let root = std::env::temp_dir().join(format!("peligames-pack-{}", std::process::id()));
    fs::create_dir_all(root.join("payload/bin")).unwrap();
    fs::create_dir_all(root.join("payload/ui")).unwrap();
    let program = service(&format!("\"result\":{VIEW}"));
    for (name, content) in [
        ("manifest.json", serde_json::to_string(&manifest()).unwrap()),
        ("payload/LICENSE", "GPL-3.0-only fixture".into()),
        ("payload/bin/example-service", program),
        (
            "payload/ui/index.native.json",
            r#"{"schema_version":1}"#.into(),
        ),
    ] {
        fs::write(root.join(name), content).unwrap();
    }
    let run = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_peligames-addon"));
        let output = command.args(args).current_dir(&root).output().unwrap();
        let text = [output.stdout, output.stderr].concat();
        (output.status.success(), String::from_utf8(text).unwrap())
    };
    let ready = "broken 0.1.0: ready to import (1 screen checked)\n";
    let page = |content: &str| {
        fs::write(root.join("payload/store.json"), content).unwrap();
        run(&["check", "manifest.json", "payload"])
    };
    let unknown = page(r#"{"colour":"red"}"#);
    let icon = page(r#"{"icon":"glyph:Not An Icon"}"#);
    let remote = page(r#"{"icon":"https://example.com/icon.png"}"#);
    let good = page(r#"{"summary":{"en":"Test"},"icon":"glyph:folder"}"#);
    let results = [
        run(&["validate-manifest", "manifest.json"]),
        run(&["check", "manifest.json", "payload"]),
        run(&["pack", "manifest.json", "payload", "output.pg"]),
        run(&["check", "output.pg"]),
        run(&["pack", "manifest.json", "payload", "output.pg"]),
    ];
    fs::remove_dir_all(&root).unwrap();
    assert!(
        !unknown.0 && unknown.1.starts_with("store.json: unknown field `colour`"),
        "{unknown:?}"
    );
    assert!(!icon.0 && icon.1.starts_with("store.json: "), "{icon:?}");
    assert!(
        remote.0 && remote.1.contains("warning: store.json: "),
        "{remote:?}"
    );
    assert_eq!(good, (true, ready.into()));
    assert_eq!(results[0], (true, "broken 0.1.0: valid\n".into()));
    assert_eq!(results[1], (true, ready.into()));
    assert!(
        results[2].0 && results[2].1.contains("\"sha256\":"),
        "{results:?}"
    );
    assert_eq!(results[3], (true, ready.into()));
    assert!(
        !results[4].0 && results[4].1.starts_with("output.pg: "),
        "{results:?}"
    );
}
