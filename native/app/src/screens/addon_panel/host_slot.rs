//! What the host shows in place of a `Control::Host` button after the user presses it.
use super::*;

pub(crate) enum HostSlot {
    /// The button stays, disabled, with this label.
    Pending(String),
    Content(AnyView),
}

impl Panel {
    pub(crate) fn set_host_slot(
        &mut self,
        control: &str,
        slot: Option<HostSlot>,
        cx: &mut Context<Self>,
    ) {
        match slot {
            Some(slot) => self.host_slots.insert(control.to_owned(), slot),
            None => self.host_slots.remove(control),
        };
        cx.notify();
    }
    #[cfg(all(test, feature = "ui-tests"))]
    pub(crate) fn host_slot(&self, control: &str) -> Option<&HostSlot> {
        self.host_slots.get(control)
    }
}
