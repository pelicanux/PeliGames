//! What is known about the chosen file: whether it can be used, what it is and its picture.
use super::*;
use peligames_desktop::{installation::game_title, pelinstall};
use std::{path::Path, sync::Arc};

#[derive(Default)]
pub(crate) struct Program {
    path: String,
    /// Nothing until the file is read.
    read: Option<Result<Facts, String>>,
    task: Option<Task<()>>,
}

#[derive(Clone)]
struct Facts {
    installer: bool,
    /// A package of Windows only installs.
    can_add: bool,
    picture: Option<Arc<Image>>,
}

/// How the file goes with what was chosen for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Match {
    Fits,
    /// It seems to be of the other option, but nobody knows it better than the person.
    Doubtful,
    Refused,
}

impl Facts {
    fn read(path: &str) -> Result<Self, String> {
        let file = validate_windows_installer(path)?;
        Ok(Self {
            installer: game_title::is_installer(&file),
            can_add: validate_windows_program(path).is_ok(),
            picture: pelinstall::icon(Path::new(&file))
                .map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Png, bytes))),
        })
    }
}

impl Program {
    pub(super) fn is_ready(&self, path: &str, action: Action) -> bool {
        self.path == path && self.facts().is_some() && self.matches(action) != Match::Refused
    }

    fn facts(&self) -> Option<&Facts> {
        self.read.as_ref()?.as_ref().ok()
    }

    pub(super) fn matches(&self, action: Action) -> Match {
        match (self.facts(), action) {
            (Some(facts), Action::Add) if !facts.can_add => Match::Refused,
            (Some(facts), _) if facts.installer != (action == Action::Install) => Match::Doubtful,
            _ => Match::Fits,
        }
    }

    pub(super) fn picture(&self) -> Option<Arc<Image>> {
        self.facts()?.picture.clone()
    }

    pub(super) fn error(&self) -> Option<&String> {
        self.read.as_ref()?.as_ref().err()
    }
}

impl Shell {
    pub(crate) fn read_installation_program(&mut self, cx: &mut Context<Self>) {
        let path = self.game_path.read(cx).content.trim().to_owned();
        if self.installation_program.path == path {
            return;
        }
        self.installation_program = Program { path: path.clone(), ..Default::default() };
        if path.is_empty() {
            return;
        }
        let read = cx.background_executor().spawn(async move { Facts::read(&path) });
        self.installation_program.task = Some(cx.spawn(async move |shell, cx| {
            let read = read.await;
            let _ = shell.update(cx, |shell, cx| {
                shell.installation_program.read = Some(read);
                cx.notify();
            });
        }));
    }
}
