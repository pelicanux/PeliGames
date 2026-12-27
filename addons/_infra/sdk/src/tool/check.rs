//! Installs the package in a temporary directory, starts its service as the launcher does and
//! validates the screens it answers with. Actions are never sent: they may change files.
use super::{locate, platform, Scratch, STORE_PAGE};
use peligames_addon_kit::{
    manifest::{Capability, Contribution, Manifest, Target, HOST_VERSION},
    native_ui::{Context, Descriptor, Request},
    package,
    protocol::{ServiceCall, ServiceContext},
    registry::Store,
    runtime::{Error, ErrorKind, Limits, ServiceHost},
    storefront::Presentation,
    ui, Result,
};
use semver::{Version, VersionReq};
use std::{fs, path::Path};

const LANGUAGES: [&str; 2] = ["en", "pt-BR"];

/// One sentence with the result, or with what is wrong.
pub fn run(bytes: &[u8]) -> Result<String> {
    let platform = platform();
    let contents = package::inspect_local(bytes)?;
    let manifest = contents.manifest;
    compatible(&manifest, &platform)?;

    let scratch = Scratch::new("check")?;
    let store = Store {
        packages: scratch.0.join("addons"),
        state_file: scratch.0.join("addons.json"),
    };
    let receipt = package::prepare_local(
        &store.packages,
        bytes,
        &package::digest(bytes),
        HOST_VERSION,
        &platform,
    )?;
    store.register(&[receipt], HOST_VERSION, &platform)?;
    for contribution in &manifest.contributions {
        descriptor(&store, &manifest, contribution, &platform)?;
    }
    if contents.files.contains_key(STORE_PAGE) {
        let installed = store.packages.join("installed").join(&manifest.id);
        store_page(&installed.join(&manifest.version).join(STORE_PAGE))?;
    }
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?
        .block_on(screens(&store, &manifest, &scratch.0, &platform))?;
    Ok(format!(
        "{} {}: ready to import ({} screen{} checked)",
        manifest.id,
        manifest.version,
        manifest.contributions.len(),
        if manifest.contributions.len() == 1 {
            ""
        } else {
            "s"
        }
    ))
}

/// What can be told from the manifest alone.
fn compatible(manifest: &Manifest, platform: &str) -> Result<()> {
    let version = Version::parse(HOST_VERSION).map_err(|e| e.to_string())?;
    let accepted = VersionReq::parse(&manifest.host_version).map_err(|e| e.to_string())?;
    if !accepted.matches(&version) {
        return Err(format!(
            "manifest.json: \"host_version\" is \"{}\", which leaves out {HOST_VERSION}, the version \
             of this kit",
            manifest.host_version
        ));
    }
    if !manifest.platforms.iter().any(|item| item == platform) {
        return Err(format!(
            "The package is for {}, and this computer is {platform}",
            manifest.platforms.join(", ")
        ));
    }
    if !manifest.dependencies.is_empty() {
        let names: Vec<_> = manifest.dependencies.keys().map(String::as_str).collect();
        return Err(format!(
            "The add-on depends on {}, and check can only start add-ons that work alone",
            names.join(", ")
        ));
    }
    if manifest.contributions.is_empty() {
        return Err(
            "manifest.json: \"contributions\" is empty, so there is no screen to open".into(),
        );
    }
    if manifest.entrypoints.service.is_none() {
        return Err(
            "manifest.json: \"entrypoints.service\" is missing, so nothing answers for the \
                    screen"
                .into(),
        );
    }
    Ok(())
}

fn descriptor(
    store: &Store,
    manifest: &Manifest,
    contribution: &Contribution,
    platform: &str,
) -> Result<()> {
    let file = manifest.entrypoints.ui.as_deref().unwrap_or_default();
    if !file.ends_with(".native.json") {
        return Err(format!(
            "manifest.json: \"entrypoints.ui\" must be a .native.json file, and it is {file}"
        ));
    }
    let bundle = ui::load_native_descriptor(
        store,
        &manifest.id,
        contribution.target.clone(),
        &contribution.route,
        HOST_VERSION,
        platform,
    )?;
    match serde_json::from_str::<Descriptor>(&bundle.source) {
        Ok(Descriptor { schema_version: 1 }) => Ok(()),
        _ => Err(format!("{file} must contain {{\"schema_version\":1}}")),
    }
}

/// The launcher ignores a page it cannot read, so this is where its author finds out.
fn store_page(file: &Path) -> Result<()> {
    let explain = |error: String| format!("{STORE_PAGE}: {error}");
    let bytes = package::bounded_read(file, 256 * 1024).map_err(explain)?;
    let page: Presentation = serde_json::from_slice(&bytes).map_err(|e| explain(e.to_string()))?;
    page.validate().map_err(explain)?;
    let pictures = page.screenshots.iter().map(|screenshot| &screenshot.image);
    if page
        .icon
        .iter()
        .chain(pictures)
        .any(|picture| picture.starts_with("https://"))
    {
        eprintln!(
            "warning: {STORE_PAGE}: PeliGames does not show https:// pictures of a package \
             imported from a file"
        );
    }
    Ok(())
}

async fn screens(store: &Store, manifest: &Manifest, root: &Path, platform: &str) -> Result<()> {
    let game = root.join("game");
    fs::create_dir(&game).map_err(|e| e.to_string())?;
    let components = root.join("components").join(&manifest.id);
    let state = store.read()?;
    let host = ServiceHost::new(Limits::default()).with_visible_diagnostics();
    let mut result = Ok(());
    'screens: for contribution in &manifest.contributions {
        for language in LANGUAGES {
            let call = ServiceCall {
                host: ServiceContext {
                    component_directory: components.clone(),
                },
                request: Request {
                    context: context(manifest, contribution, language, &game),
                    action: None,
                },
            };
            let params = serde_json::to_value(call).map_err(|e| e.to_string())?;
            let answer = match host.submit(
                store.clone(),
                &state,
                &manifest.id,
                "native.view",
                params,
                HOST_VERSION,
                platform,
            ) {
                Ok(pending) => pending.wait().await,
                Err(error) => Err(error),
            };
            result = answer
                .map_err(|error| explain(&error))
                .and_then(locate::view)
                .map_err(|error| {
                    format!("Screen \"{}\" ({language}): {error}", contribution.route)
                });
            if result.is_err() {
                break 'screens;
            }
        }
    }
    let stopped = host.shutdown().await;
    result?;
    stopped.map_err(|error| format!("The service did not stop when asked: {error}"))
}

/// A made-up game, so that nothing from the person's library reaches the service.
fn context(
    manifest: &Manifest,
    contribution: &Contribution,
    language: &str,
    game: &Path,
) -> Context {
    let mut context = Context {
        language: language.into(),
        ..Default::default()
    };
    if contribution.target != Target::Settings {
        context.directory = manifest
            .capabilities
            .contains(&Capability::GameFiles)
            .then(|| game.into());
        context.overview = contribution.target == Target::GameOverview;
        context.game_id = Some("check".into());
        context.game_name = Some("Check".into());
        context.launch = manifest
            .capabilities
            .contains(&Capability::NativeLaunch)
            .then(Default::default);
    }
    context
}

fn explain(error: &Error) -> String {
    let message = &error.message;
    match error.kind {
        ErrorKind::Startup => "the service did not start; its file must be a program for this \
                               computer"
            .into(),
        ErrorKind::Crashed => "the service ended before answering; what it printed is above".into(),
        ErrorKind::Timeout => format!("the service took too long ({message})"),
        ErrorKind::Protocol if message.contains("identity") => {
            "the service answered with another id or version; compile it again with the current \
             manifest.json"
                .into()
        }
        ErrorKind::Protocol if message.contains("too large") => {
            "the answer is larger than 1 MiB; show less at a time".into()
        }
        ErrorKind::Protocol => {
            "the service wrote something else to its output, where only answers \
                                go; use eprintln! instead of println!"
                .into()
        }
        ErrorKind::Remote if error.remote_code == Some(-32601) => {
            "the service does not answer native.view".into()
        }
        ErrorKind::Remote => format!("the service answered with an error: {message}"),
        _ => message.clone(),
    }
}
