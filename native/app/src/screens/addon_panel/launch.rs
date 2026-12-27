//! Launch facts and choices of integrations that take part in opening the game.
//! Everything here reads and writes files: call it from a background task.
use super::{Context, Panel, ui};
use peligames_desktop::{
    DesktopServices,
    library::{LibraryGame, Sources},
};
use serde_json::Value;
use std::path::Path;

pub(super) type Binding = (Sources, LibraryGame);

/// Fills in the launch facts for the packages that receive them. The host marks those by
/// opening the panel with an empty block.
pub(super) fn describe(
    host: &DesktopServices,
    addon_id: &str,
    binding: Option<&Binding>,
    context: &mut ui::Context,
) -> Result<(), String> {
    if let (Some(launch), Some((sources, game))) = (&mut context.launch, binding) {
        *launch = host.addon_launch_context(addon_id, sources, game)?;
    }
    Ok(())
}

/// Applies the `launch` part of an answer: a `selection`, environment in `line`, or both.
/// A block without a selection always sets the line, and a missing line removes it.
pub(super) fn apply(
    host: &DesktopServices,
    addon_id: &str,
    (sources, game): &Binding,
    directory: Option<&Path>,
    launch: &Value,
) -> Result<(), String> {
    let selection = launch.get("selection");
    if let Some(selection) = selection {
        host.select_addon_launch(addon_id, sources, game, selection)?;
    }
    if selection.is_none() || launch.get("line").is_some() {
        let directory = directory.ok_or("Game directory unavailable")?;
        let line = launch.get("line").and_then(Value::as_str);
        host.synchronize_addon_launch(addon_id, sources, game, directory, line)?;
    }
    Ok(())
}

impl Panel {
    /// Tells the add-on that the game opened or closed, keeping the page the person is on.
    pub fn set_running(&mut self, running: bool, cx: &mut Context<Self>) {
        if self.context.running != running {
            self.context.running = running;
            self.launch_changed(cx);
        }
    }

    /// The launch settings of the game changed outside this page.
    pub fn launch_changed(&mut self, cx: &mut Context<Self>) {
        self.stale = true;
        self.refresh_stale(cx);
    }

    /// Asks for the view again when the context changed after the last request started.
    pub(super) fn refresh_stale(&mut self, cx: &mut Context<Self>) {
        if self.stale && self.request.is_none() {
            self.load_inner(None, true, cx);
        }
    }
}

#[cfg(test)]
mod tests;
