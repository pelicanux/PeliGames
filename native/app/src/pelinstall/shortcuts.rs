//! Desktop shortcuts of the game: what exists and what will be done with it.
use super::{Assistant, Mode, Step};
use gpui::*;
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Shortcuts {
    pub create: bool,
    pub existing: Vec<PathBuf>,
    pub remove: bool,
    pub update: bool,
    pub checking: bool,
    pub failed: bool,
    revision: u64,
    pub created: Option<PathBuf>,
    pub updated: usize,
    pub removed: usize,
}

impl Shortcuts {
    /// Every choice depends on the shortcuts found, so another set clears them.
    pub fn replace(&mut self, existing: Vec<PathBuf>) {
        self.existing = existing;
        self.clear_choices();
    }

    pub fn clear_choices(&mut self) {
        self.create = false;
        self.remove = false;
        self.update = false;
    }

    fn receive(&mut self, existing: Vec<PathBuf>) {
        if existing.is_empty() {
            self.remove = false;
            self.update = false;
        } else {
            self.create = false;
        }
        self.existing = existing;
    }

    /// The first switch creates a shortcut, or removes the ones that exist.
    pub fn toggle_first(&mut self) {
        if self.existing.is_empty() {
            self.create = !self.create;
        } else {
            self.remove = !self.remove;
            if self.remove {
                self.update = false;
            }
        }
    }

    pub fn toggle_update(&mut self) {
        self.update = !self.update;
        self.remove = false;
    }
}

impl Assistant {
    /// The shortcuts may change on the desktop while the repair is reviewed.
    pub(super) fn refresh_shortcuts(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.mode != Some(Mode::Repair) || self.step != Step::Review || self.busy {
            return;
        }
        let Some(id) = self.target().map(|target| target.program.id.clone()) else {
            return;
        };
        self.shortcuts.revision += 1;
        self.shortcuts.checking = true;
        self.shortcuts.failed = false;
        let revision = self.shortcuts.revision;
        self.run(
            window,
            cx,
            move |services, home| services.program_shortcuts(home, &id),
            move |assistant, found, _, _| {
                if assistant.shortcuts.revision != revision {
                    return;
                }
                assistant.shortcuts.checking = false;
                match found {
                    Ok(existing) => assistant.shortcuts.receive(existing),
                    Err(error) => {
                        assistant.shortcuts.failed = true;
                        assistant.error = Some(error);
                    }
                }
            },
        );
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::Shortcuts;

    #[core::prelude::v1::test]
    fn removing_and_updating_exclude_each_other_and_need_a_shortcut() {
        let mut shortcuts = Shortcuts::default();
        shortcuts.toggle_first();
        assert!(shortcuts.create);
        shortcuts.receive(vec!["/d/game.desktop".into()]);
        assert!(!shortcuts.create);
        shortcuts.toggle_update();
        shortcuts.toggle_first();
        assert!(shortcuts.remove && !shortcuts.update);
        shortcuts.toggle_update();
        assert!(shortcuts.update && !shortcuts.remove);
        shortcuts.receive(Vec::new());
        assert!(!shortcuts.update && !shortcuts.remove);
    }
}
