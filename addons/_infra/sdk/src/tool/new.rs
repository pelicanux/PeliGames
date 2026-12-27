//! Writes a project of its own from the template, already pointing at this version of the kit.
use peligames_addon_kit::{
    manifest::{identifier, Manifest},
    Result,
};
use std::{fs, path::Path};

const KIT_REPOSITORY: &str = "https://github.com/pelicanux/PeliGames";
/// Tag of the repository that holds this version of the kit.
const KIT_TAG: &str = concat!("addon-kit-v", env!("CARGO_PKG_VERSION"));

const TEMPLATE_KIT: &str = r#"path = "../../sdk""#;
const TEMPLATE_CRATE: &str = "peligames-example-service";

macro_rules! template {
    ($($name:literal),* $(,)?) => {
        [$(($name, include_str!(concat!("../../../template/", $name)))),*]
    };
}
/// Copied as they are.
const FILES: [(&str, &str); 11] = template![
    ".gitignore",
    "Cargo.toml",
    "service/src/main.rs",
    "service/src/screen.rs",
    "service/src/settings.rs",
    "service/src/tests.rs",
    "service/src/text.rs",
    "store.json",
    "ui/index.native.json",
    "ui/locales/en.json",
    "ui/locales/pt-BR.json",
];

pub fn run(directory: &Path, kit: Option<&Path>) -> Result<()> {
    let id = directory
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Give the new project a directory name")?;
    identifier(id).map_err(|_| {
        format!(
            "\"{id}\" cannot be the name of an add-on: use lowercase letters, digits and single \
             hyphens, starting with a letter, such as my-addon"
        )
    })?;
    let kit = match kit {
        Some(path) => local_kit(path)?,
        None => format!("git = \"{KIT_REPOSITORY}\", tag = \"{KIT_TAG}\""),
    };
    let mut files: Vec<(&str, String)> = FILES
        .iter()
        .map(|(name, content)| (*name, (*content).to_owned()))
        .collect();
    files.push(("manifest.json", manifest(id)?));
    files.push(("service/Cargo.toml", service(id, &kit)?));
    files.push(("LICENSE", license()?));

    fs::create_dir(directory).map_err(|e| format!("{}: {e}", directory.display()))?;
    for (name, content) in files {
        let file = directory.join(name);
        file.parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&file, content))
            .map_err(|e| format!("{}: {e}", file.display()))?;
    }
    println!("Created {id} in {}", directory.display());
    Ok(())
}

fn local_kit(path: &Path) -> Result<String> {
    let path = path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if !path.join("Cargo.toml").is_file() {
        return Err(format!("{} is not the kit's sdk directory", path.display()));
    }
    let path = path.to_str().ok_or("The path of the kit is not UTF-8")?;
    Ok(format!("path = {}", serde_json::json!(path)))
}

fn manifest(id: &str) -> Result<String> {
    let mut manifest: Manifest =
        serde_json::from_str(include_str!("../../../template/manifest.json"))
            .map_err(|e| e.to_string())?;
    let mut words = id.replace('-', " ");
    words[..1].make_ascii_uppercase();
    manifest.id = id.into();
    manifest.name = words.clone();
    manifest.summary = "Shows a greeting in the style you choose.".into();
    manifest.author = "Your name".into();
    manifest.repository = format!("https://example.com/{id}");
    manifest.entrypoints.service = Some(format!("bin/{id}"));
    for contribution in &mut manifest.contributions {
        contribution.title = words.clone();
    }
    manifest.validate()?;
    let json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    Ok(json + "\n")
}

fn service(id: &str, kit: &str) -> Result<String> {
    let mut content = include_str!("../../../template/service/Cargo.toml").to_owned();
    for (from, to) in [
        (TEMPLATE_CRATE, format!("{id}-service")),
        (TEMPLATE_KIT, kit.to_owned()),
    ] {
        if content.matches(from).count() != 1 {
            return Err(format!("The template no longer contains {from}"));
        }
        content = content.replace(from, &to);
    }
    Ok(content)
}

/// The text of the license alone: the notice above it is about PeliGames itself.
fn license() -> Result<String> {
    let text = include_str!("../../LICENSE");
    let start = text
        .find("                    GNU GENERAL PUBLIC LICENSE")
        .ok_or("The license text was not found")?;
    Ok(text[start..].to_owned())
}
