//! From the project's source to a checked package, in one command.
use super::{check, notices, platform, Scratch, STORE_PAGE};
use peligames_addon_kit::{manifest::Manifest, package, Result};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub fn run(project: &Path) -> Result<()> {
    let mut manifest: Manifest = crate::read_json(&project.join("manifest.json"))?;
    manifest
        .validate()
        .map_err(|e| format!("manifest.json: {e}"))?;
    let platform = platform();
    if !manifest.platforms.contains(&platform) {
        return Err(format!(
            "manifest.json: \"platforms\" does not include this computer's, {platform}"
        ));
    }
    // The package carries a program for this platform only.
    manifest.platforms = vec![platform.clone()];
    let service = manifest
        .entrypoints
        .service
        .clone()
        .ok_or("manifest.json: \"entrypoints.service\" is missing")?;

    let program = compile(project)?;
    let scratch = Scratch::new("build")?;
    let payload = scratch.0.join("payload");
    let copy = |from: &Path, to: &str| -> Result<()> {
        let target = payload.join(to);
        fs::create_dir_all(target.parent().ok_or("Invalid package path")?)
            .and_then(|()| fs::copy(from, &target))
            .map(drop)
            .map_err(|e| format!("{}: {e}", from.display()))
    };
    copy(&program, &service)?;
    copy(&project.join("LICENSE"), "LICENSE")?;
    if project.join(STORE_PAGE).is_file() {
        copy(&project.join(STORE_PAGE), STORE_PAGE)?;
    }
    if let Some(ui) = &manifest.entrypoints.ui {
        copy(&project.join(ui), ui)?;
    }
    let own_notices = project.join("licenses");
    if own_notices.is_dir() {
        for entry in fs::read_dir(&own_notices).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or("licenses: file name is not UTF-8")?;
            copy(&path, &format!("licenses/{name}"))?;
        }
    }
    let target = payload.join(notices::FILE);
    fs::create_dir_all(payload.join("licenses"))
        .map_err(|e| e.to_string())
        .and_then(|()| notices::collect(project))
        .and_then(|text| fs::write(target, text).map_err(|e| e.to_string()))?;

    let bytes = package::pack(manifest.clone(), &payload)?;
    let checked = check::run(&bytes)?;
    let name = format!("{}-{}-{platform}.pg", manifest.id, manifest.version);
    let output = project.join("dist").join(&name);
    fs::create_dir_all(project.join("dist"))
        .and_then(|()| fs::write(&output, &bytes))
        .map_err(|e| format!("{}: {e}", output.display()))?;
    println!("{checked}");
    println!("Package: dist/{name}");
    Ok(())
}

/// Runs Cargo and returns the only program it produced.
fn compile(project: &Path) -> Result<PathBuf> {
    let mut command = cargo(project);
    command.args([
        "--config",
        &format!("build.rustflags={}", Value::from(anonymous_paths(project)?)),
    ]);
    let output = command
        .args([
            "build",
            "--release",
            "--message-format=json-render-diagnostics",
        ])
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("Could not run cargo: {e}"))?;
    if !output.status.success() {
        return Err("The add-on did not compile; see the messages above".into());
    }
    let programs: Vec<PathBuf> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|message| message["reason"] == "compiler-artifact")
        .filter_map(|message| message["executable"].as_str().map(PathBuf::from))
        .collect();
    match programs.as_slice() {
        [program] => Ok(program.clone()),
        found => Err(format!(
            "The project must produce one program, the service, and it produced {}",
            found.len()
        )),
    }
}

/// Without this the program would contain the folders, and so the name, of whoever compiled it.
fn anonymous_paths(project: &Path) -> Result<Vec<String>> {
    let project = project.canonicalize().map_err(|e| e.to_string())?;
    // When several apply, the compiler uses the last one.
    let folders = [
        (std::env::var_os("HOME").map(PathBuf::from), "/home"),
        (std::env::var_os("CARGO_HOME").map(PathBuf::from), "/cargo"),
        (Some(project), "/addon"),
    ];
    Ok(folders
        .into_iter()
        .filter_map(|(folder, name)| Some((folder?.into_os_string().into_string().ok()?, name)))
        .filter(|(folder, _)| folder.len() > 1)
        .map(|(folder, name)| format!("--remap-path-prefix={folder}={name}"))
        .collect())
}

/// Cargo as the person has it configured, in the directory of the project.
pub(super) fn cargo(project: &Path) -> Command {
    let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.current_dir(project);
    command
}
