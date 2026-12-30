//! What another program asked the launcher to do, on the command line or through the open instance.
use peligames_core::steam_shortcut::FULL_SCREEN;
use serde::{Deserialize, Serialize};

const LINK_LIMIT: usize = 8192;
const SHOWN_LIMIT: usize = 200;

/// A request for the launcher window. Links carry the add-on that registered them;
/// their meaning belongs to that add-on and never to the launcher.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenRequest {
    Focus,
    FullScreen,
    ShowGame(String),
    AddonLink { addon_id: String, link: String },
    Unsupported(String),
}

/// How this process was started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invocation {
    Launcher(OpenRequest),
    Shortcut(String),
    Monitor,
    /// The installation assistant, alone, for the given Windows file or without one.
    Installer(Option<String>),
}

/// Requests beyond the plain entry used by earlier launchers.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
enum Envelope {
    FullScreen,
    AddonLink { addon_id: String, link: String },
    Unsupported(String),
}

/// Never repeats what follows the scheme: links may carry download tokens.
fn unsupported(value: &str) -> OpenRequest {
    let shown = match value.split_once("://") {
        Some((scheme, _)) => format!("{scheme}://"),
        None => value.into(),
    };
    OpenRequest::Unsupported(
        shown
            .chars()
            .filter(|c| !c.is_control())
            .take(SHOWN_LIMIT)
            .collect(),
    )
}

fn valid_link(link: &str) -> bool {
    let Some((scheme, rest)) = link.split_once(':') else {
        return false;
    };
    link.len() <= LINK_LIMIT
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-'))
        && !rest.is_empty()
        && !link.chars().any(|c| c.is_control() || c.is_whitespace())
}

fn addon_link(addon_id: &str, link: &str) -> OpenRequest {
    if peligames_addon_kit::manifest::identifier(addon_id).is_err() || !valid_link(link) {
        return unsupported(link);
    }
    OpenRequest::AddonLink {
        addon_id: addon_id.into(),
        link: link.into(),
    }
}

impl OpenRequest {
    /// Same message as earlier launchers sharing this profile: nothing, or one text entry.
    pub(super) fn to_entry(&self) -> Option<String> {
        let envelope = match self {
            Self::Focus => return None,
            Self::ShowGame(id) => return Some(id.clone()),
            Self::FullScreen => Envelope::FullScreen,
            Self::AddonLink { addon_id, link } => Envelope::AddonLink {
                addon_id: addon_id.clone(),
                link: link.clone(),
            },
            Self::Unsupported(value) => Envelope::Unsupported(value.clone()),
        };
        serde_json::to_string(&envelope).ok()
    }

    pub(super) fn from_entry(entry: Option<String>) -> Self {
        let Some(entry) = entry.filter(|entry| !entry.is_empty()) else {
            return Self::Focus;
        };
        match serde_json::from_str(&entry) {
            Ok(Envelope::AddonLink { addon_id, link }) => addon_link(&addon_id, &link),
            Ok(Envelope::Unsupported(value)) => unsupported(&value),
            Ok(Envelope::FullScreen) => Self::FullScreen,
            Err(_) if entry.contains("://") => unsupported(&entry),
            Err(_) => Self::ShowGame(entry),
        }
    }
}

pub fn parse(args: &[String]) -> Result<Invocation, String> {
    let args: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    Ok(match args.as_slice() {
        [] | ["--launcher"] => Invocation::Launcher(OpenRequest::Focus),
        [FULL_SCREEN] => Invocation::Launcher(OpenRequest::FullScreen),
        [crate::launch_request::MONITOR_ARG] => Invocation::Monitor,
        ["--launch-game", id] if !id.is_empty() => Invocation::Shortcut((*id).into()),
        ["--launch-game", ..] => {
            return Err("Use --launch-game seguido da identificação do jogo.".into());
        }
        ["--show-game", id] if !id.is_empty() => {
            Invocation::Launcher(OpenRequest::ShowGame((*id).into()))
        }
        ["--addon-link", addon_id, link] => Invocation::Launcher(addon_link(addon_id, link)),
        ["--install"] => Invocation::Installer(None),
        ["--install", file] if !file.is_empty() => Invocation::Installer(Some((*file).into())),
        // "Open with" passes only the file. Links and options never reach the assistant.
        [file] if !file.is_empty() && !file.starts_with('-') && !file.contains("://") => {
            Invocation::Installer(Some((*file).into()))
        }
        [first, ..] => Invocation::Launcher(unsupported(first)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invocation(args: &[&str]) -> Result<Invocation, String> {
        let args: Vec<String> = std::iter::once("peligames")
            .chain(args.iter().copied())
            .map(String::from)
            .collect();
        parse(&args)
    }

    #[test]
    fn shortcut_arguments_are_not_interpreted_as_shell_commands() {
        assert_eq!(
            invocation(&["--launch-game", "external:Steam:native:42"]).unwrap(),
            Invocation::Shortcut("external:Steam:native:42".into())
        );
        assert!(invocation(&["--launch-game"]).is_err());
        assert!(invocation(&["--launch-game", ""]).is_err());
        assert!(invocation(&["--launch-game", "game", "extra"]).is_err());
    }

    #[test]
    fn launcher_requests_come_from_the_command_line() {
        for args in [&[][..], &["--launcher"]] {
            assert_eq!(
                invocation(args).unwrap(),
                Invocation::Launcher(OpenRequest::Focus)
            );
        }
        assert_eq!(
            invocation(&["--full-screen"]).unwrap(),
            Invocation::Launcher(OpenRequest::FullScreen)
        );
        assert_eq!(
            invocation(&["--show-game", "/games/a b.exe"]).unwrap(),
            Invocation::Launcher(OpenRequest::ShowGame("/games/a b.exe".into()))
        );
        assert_eq!(
            invocation(&["--addon-link", "example", "scheme://host/1?key=a"]).unwrap(),
            Invocation::Launcher(OpenRequest::AddonLink {
                addon_id: "example".into(),
                link: "scheme://host/1?key=a".into(),
            })
        );
    }

    #[test]
    fn a_windows_file_opens_only_the_installer() {
        assert_eq!(invocation(&["--install"]).unwrap(), Invocation::Installer(None));
        for args in [&["--install", "/games/a b.exe"][..], &["/games/a b.exe"]] {
            assert_eq!(
                invocation(args).unwrap(),
                Invocation::Installer(Some("/games/a b.exe".into()))
            );
        }
        assert_eq!(
            invocation(&["--install", "/games/a.exe", "extra"]).unwrap(),
            Invocation::Launcher(OpenRequest::Unsupported("--install".into()))
        );
    }

    #[test]
    fn unusable_links_are_reported_without_their_contents() {
        for args in [
            &["--addon-link", "../bad", "scheme://host/secret"][..],
            &["--addon-link", "example", "scheme://host/with space secret"],
            &["scheme://host/secret"],
        ] {
            assert_eq!(
                invocation(args).unwrap(),
                Invocation::Launcher(OpenRequest::Unsupported("scheme://".into()))
            );
        }
        // An option can never reach the add-on in place of a link.
        assert_eq!(
            invocation(&["--addon-link", "example", "--help"]).unwrap(),
            Invocation::Launcher(OpenRequest::Unsupported("--help".into()))
        );
    }

    #[test]
    fn requests_survive_the_trip_to_the_open_launcher() {
        for request in [
            OpenRequest::Focus,
            OpenRequest::FullScreen,
            OpenRequest::ShowGame("external:Steam:native:42".into()),
            OpenRequest::AddonLink {
                addon_id: "example".into(),
                link: "scheme://host/\"quoted\"".into(),
            },
            OpenRequest::Unsupported("--other".into()),
        ] {
            assert_eq!(OpenRequest::from_entry(request.to_entry()), request);
        }
    }

    #[test]
    fn a_bare_link_from_an_earlier_launcher_is_not_mistaken_for_a_game() {
        assert_eq!(
            OpenRequest::from_entry(Some("scheme://host/secret".into())),
            OpenRequest::Unsupported("scheme://".into())
        );
    }
}
