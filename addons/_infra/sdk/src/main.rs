//! `peligames-addon`: creates, checks and packages add-ons.
#[cfg(feature = "tool")]
mod tool;

use peligames_addon_kit::{catalog::Catalog, manifest::Manifest, package, Result};
use std::{fs, io::Write, path::Path};

const USAGE: &str = "\
Usage: peligames-addon COMMAND

  new DIRECTORY [--kit SDK_DIRECTORY]   Create an add-on project
  build [DIRECTORY]                     Compile, package and check the project
  check PACKAGE.pg                      Start the add-on and check its screens
  check MANIFEST PAYLOAD                The same, for files not packaged yet
  pack MANIFEST PAYLOAD OUTPUT.pg       Package files that are already compiled
  validate-manifest FILE
  validate-catalog FILE";

fn read_json<T: serde::de::DeserializeOwned>(file: &Path) -> Result<T> {
    let describe = |error: String| format!("{}: {error}", file.display());
    serde_json::from_slice(&fs::read(file).map_err(|e| describe(e.to_string()))?)
        .map_err(|e| describe(e.to_string()))
}

fn pack(manifest: &Path, payload: &Path) -> Result<Vec<u8>> {
    let payload = payload
        .canonicalize()
        .map_err(|e| format!("{}: {e}", payload.display()))?;
    package::pack(read_json(manifest)?, &payload)
}

fn write_new(output: &str, bytes: &[u8]) -> Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .map_err(|e| format!("{output}: {e}"))?;
    if let Err(error) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        drop(file);
        fs::remove_file(output).map_err(|e| format!("{error}; output cleanup failed: {e}"))?;
        return Err(error.to_string());
    }
    Ok(())
}

fn run(args: &[&str]) -> Result<()> {
    match args {
        ["validate-manifest", file] => {
            let manifest: Manifest = read_json(Path::new(file))?;
            manifest.validate()?;
            println!("{} {}: valid", manifest.id, manifest.version);
        }
        ["validate-catalog", file] => {
            let catalog: Catalog = read_json(Path::new(file))?;
            catalog.validate()?;
            println!("{} catalog entries: valid", catalog.addons.len());
        }
        ["pack", manifest, payload, output] => {
            let bytes = pack(Path::new(manifest), Path::new(payload))?;
            write_new(output, &bytes)?;
            println!(
                "{}",
                serde_json::json!({"file":output, "bytes":bytes.len(), "sha256":package::digest(&bytes)})
            );
        }
        #[cfg(feature = "tool")]
        ["new", directory] => tool::new::run(Path::new(directory), None)?,
        #[cfg(feature = "tool")]
        ["new", directory, "--kit", kit] => {
            tool::new::run(Path::new(directory), Some(Path::new(kit)))?
        }
        #[cfg(feature = "tool")]
        ["build"] => tool::build::run(Path::new("."))?,
        #[cfg(feature = "tool")]
        ["build", directory] => tool::build::run(Path::new(directory))?,
        #[cfg(feature = "tool")]
        ["check", file] => {
            let bytes = package::bounded_read(Path::new(file), package::MAX_ARCHIVE_BYTES)
                .map_err(|e| format!("{file}: {e}"))?;
            println!("{}", tool::check::run(&bytes)?);
        }
        #[cfg(feature = "tool")]
        ["check", manifest, payload] => {
            let bytes = pack(Path::new(manifest), Path::new(payload))?;
            println!("{}", tool::check::run(&bytes)?);
        }
        #[cfg(not(feature = "tool"))]
        ["new" | "build" | "check", ..] => {
            return Err("Install peligames-addon with `--features tool` to use this command".into())
        }
        ["help" | "--help" | "-h"] => println!("{USAGE}"),
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if let Err(error) = run(&args) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
