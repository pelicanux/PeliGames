//! Follows the tutorial to the letter: its commands, its edits and the results it promises.
//! The kit comes from a Git repository made here, with the tag a published project asks for.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const TOOL: &str = env!("CARGO_BIN_EXE_peligames-addon");
const REPOSITORY: &str = "https://github.com/pelicanux/PeliGames";
const TAG: &str = concat!("addon-kit-v", env!("CARGO_PKG_VERSION"));
const ENGLISH: &str = include_str!("../../docs/tutorial.md");
const PORTUGUESE: &str = include_str!("../../docs/tutorial.pt-BR.md");

struct Scratch(PathBuf);
impl Scratch {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("peligames-{name}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path.canonicalize().unwrap())
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A fenced block and the file named in backticks just before it.
struct Block<'a> {
    language: &'a str,
    file: Option<&'a str>,
    lines: Vec<&'a str>,
}
fn blocks(document: &str) -> Vec<Block<'_>> {
    let (mut found, mut before, mut lines) = (Vec::new(), "", document.lines());
    while let Some(line) = lines.next() {
        if let Some(language) = line.strip_prefix("```") {
            found.push(Block {
                language,
                file: before.rsplit('`').nth(1),
                lines: lines.by_ref().take_while(|line| *line != "```").collect(),
            });
        } else if !line.is_empty() {
            before = line;
        }
    }
    found
}

fn run(program: &str, args: &[&str], directory: &Path, environment: &[(&str, String)]) -> String {
    let output = Command::new(program)
        .args(args)
        .current_dir(directory)
        .env_remove("CARGO_TARGET_DIR")
        .envs(environment.iter().map(|(name, value)| (name, value)))
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(
        output.status.success(),
        "{program} {args:?}\n{text}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    text
}

fn apply(edit: &Block, project: &Path) {
    let side = |removed: char| -> String {
        edit.lines
            .iter()
            .filter(|line| !line.starts_with(removed))
            .map(|line| format!("{}\n", &line[1..]))
            .collect()
    };
    let file = project.join(edit.file.unwrap());
    let content = fs::read_to_string(&file).unwrap();
    let (old, new) = (side('+'), side('-'));
    assert_eq!(
        content.matches(&old).count(),
        1,
        "{}: {old}",
        file.display()
    );
    fs::write(&file, content.replace(&old, &new)).unwrap();
}

fn copy(from: &Path, to: &Path) {
    if from.is_dir() {
        if from.ends_with("target") {
            return;
        }
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            copy(&entry.path(), &to.join(entry.file_name()));
        }
    } else {
        fs::copy(from, to).unwrap();
    }
}

/// Publishes this kit in a local repository and answers with the settings that make Git find it
/// at the public address, without any network access.
fn publish_locally(root: &Path) -> (Vec<(&'static str, String)>, String) {
    let infra = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let repository = root.join("repository");
    for folder in ["sdk", "template"] {
        copy(
            &infra.join(folder),
            &repository.join("addons/_infra").join(folder),
        );
    }
    fs::copy(
        infra.join("README.md"),
        repository.join("addons/_infra/README.md"),
    )
    .unwrap();
    for args in [
        &["init", "--quiet"][..],
        &["add", "--all"],
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--quiet",
            "-m",
            "Kit",
        ],
        &["tag", TAG],
    ] {
        run("git", args, &repository, &[]);
    }
    let commit = run("git", &["rev-parse", "HEAD"], &repository, &[]);

    // A Cargo home of its own, sharing only the libraries already downloaded.
    let home = root.join("cargo-home");
    fs::create_dir(&home).unwrap();
    let shared = std::env::var_os("CARGO_HOME").map_or_else(
        || PathBuf::from(std::env::var_os("HOME").unwrap()).join(".cargo"),
        PathBuf::from,
    );
    std::os::unix::fs::symlink(shared.join("registry"), home.join("registry")).unwrap();
    let nowhere = "http://127.0.0.1:9".to_owned();
    let environment = vec![
        ("CARGO_HOME", home.display().to_string()),
        ("CARGO_NET_GIT_FETCH_WITH_CLI", "true".into()),
        ("CARGO_NET_RETRY", "0".into()),
        ("CARGO_HTTP_PROXY", nowhere.clone()),
        ("GIT_CONFIG_COUNT", "2".into()),
        (
            "GIT_CONFIG_KEY_0",
            format!("url.file://{}.insteadOf", repository.display()),
        ),
        ("GIT_CONFIG_VALUE_0", REPOSITORY.into()),
        ("GIT_CONFIG_KEY_1", "http.proxy".into()),
        ("GIT_CONFIG_VALUE_1", nowhere),
    ];
    (environment, commit.trim().to_owned())
}

/// The versions already downloaded, so that Cargo does not look for newer ones.
fn lock(id: &str, commit: &str) -> String {
    let kit = "name = \"peligames-addon-kit\"\nversion = \"0.1.0\"\n";
    let template = include_str!("../../template/Cargo.lock");
    assert_eq!(template.matches(kit).count(), 1);
    template
        .replace(
            kit,
            &format!("{kit}source = \"git+{REPOSITORY}?tag={TAG}#{commit}\"\n"),
        )
        .replace("peligames-example-service", &format!("{id}-service"))
}

#[test]
fn both_languages_have_the_same_steps() {
    let steps = |document| -> Vec<(String, Option<String>, String)> {
        blocks(document)
            .into_iter()
            .map(|b| {
                (
                    b.language.into(),
                    b.file.map(Into::into),
                    b.lines.join("\n"),
                )
            })
            .collect()
    };
    let commands = |document| {
        steps(document)
            .into_iter()
            .map(|(language, file, text)| {
                (language.clone(), file.filter(|_| language == "diff"), text)
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(commands(ENGLISH), commands(PORTUGUESE));
    let headings = |document: &str| document.lines().filter(|l| l.starts_with('#')).count();
    assert_eq!(headings(ENGLISH), headings(PORTUGUESE));
}

#[test]
fn the_tutorial_works_from_the_first_command_to_the_last() {
    let root = Scratch::new("tutorial");
    let (environment, commit) = publish_locally(&root.0);
    let mut directory = root.0.join("work");
    fs::create_dir(&directory).unwrap();
    let mut output = String::new();
    let mut commands = 0;
    for block in blocks(ENGLISH) {
        match block.language {
            "sh" => {
                output.clear();
                for line in block.lines {
                    commands += 1;
                    let words: Vec<_> = line.split(' ').collect();
                    match words.as_slice() {
                        // The tool under test is the one already compiled from this source.
                        ["cargo", "install", rest @ ..] => assert_eq!(
                            rest,
                            [
                                "--git",
                                REPOSITORY,
                                "--tag",
                                TAG,
                                "--features",
                                "tool",
                                env!("CARGO_PKG_NAME")
                            ]
                        ),
                        ["cd", folder] => directory.push(folder),
                        ["peligames-addon", args @ ..] => {
                            output += &run(TOOL, args, &directory, &environment);
                            if let ["new", id] = args {
                                fs::write(directory.join(id).join("Cargo.lock"), lock(id, &commit))
                                    .unwrap();
                            }
                        }
                        [program, args @ ..] => {
                            output += &run(program, args, &directory, &environment)
                        }
                        [] => unreachable!(),
                    }
                }
            }
            "text" => {
                for expected in block.lines {
                    assert!(output.contains(expected), "{expected}\nis not in\n{output}");
                }
            }
            // The page of the Hub is shown exactly as the new project has it.
            "json" => {
                let read = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
                let file = fs::read_to_string(directory.join("store.json")).unwrap();
                assert_eq!(read(&block.lines.join("\n")), read(&file));
            }
            "diff" => apply(&block, &directory),
            other => panic!("The tutorial has a block this test does not follow: {other}"),
        }
    }
    assert!(commands >= 8, "{commands}");

    let package = directory.join("dist/my-addon-0.2.0-linux-x86_64.pg");
    let contents =
        peligames_addon_kit::package::inspect_local(&fs::read(&package).unwrap()).unwrap();
    let files: Vec<_> = contents.files.keys().map(String::as_str).collect();
    assert_eq!(
        files,
        [
            "LICENSE",
            "bin/my-addon",
            "licenses/Rust-Dependencies.txt",
            "store.json",
            "ui/index.native.json"
        ]
    );
    assert_eq!(contents.manifest.platforms, ["linux-x86_64"]);

    // The package does not tell where it was compiled, and carries the notices it needs.
    let unpacked = root.0.join("unpacked");
    let bytes = fs::read(&package).unwrap();
    peligames_addon_kit::package::prepare_local(
        &unpacked,
        &bytes,
        &peligames_addon_kit::package::digest(&bytes),
        peligames_addon_kit::manifest::HOST_VERSION,
        "linux-x86_64",
    )
    .unwrap();
    let installed = unpacked.join("installed/my-addon/0.2.0");
    let program = fs::read(installed.join("bin/my-addon")).unwrap();
    for private in [std::env::var("HOME").unwrap(), root.0.display().to_string()] {
        let found = program
            .windows(private.len())
            .any(|part| part == private.as_bytes());
        assert!(!found, "The program contains {private}");
    }
    let notices = fs::read_to_string(installed.join("licenses/Rust-Dependencies.txt")).unwrap();
    for library in ["serde", "serde_json", "semver", "peligames-addon-kit"] {
        assert!(
            notices.contains(&format!("\n===== {library} ")),
            "{library}"
        );
    }
    assert!(!notices.contains("License text not included"), "{notices}");
    assert!(!notices.contains("serde_derive"));
}

#[test]
fn a_local_copy_of_the_kit_can_be_used_and_bad_names_are_explained() {
    let root = Scratch::new("new");
    let kit = env!("CARGO_MANIFEST_DIR");
    run(TOOL, &["new", "with-local-kit", "--kit", kit], &root.0, &[]);
    let project = root.0.join("with-local-kit");
    let service = fs::read_to_string(project.join("service/Cargo.toml")).unwrap();
    assert!(service.contains(&format!("path = \"{kit}\"")), "{service}");
    run(TOOL, &["validate-manifest", "manifest.json"], &project, &[]);

    let refused = |args: &[&str]| {
        let output = Command::new(TOOL)
            .args(args)
            .current_dir(&root.0)
            .output()
            .unwrap();
        assert!(!output.status.success());
        String::from_utf8(output.stderr).unwrap()
    };
    assert!(refused(&["new", "My Addon"]).contains("such as my-addon"));
    assert!(refused(&["new", "with-local-kit"]).contains("with-local-kit: "));
    assert!(refused(&["new", "other", "--kit", "missing"]).contains("missing: "));
    assert!(!root.0.join("other").exists());
}
