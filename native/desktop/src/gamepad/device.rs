//! Which devices are controllers.

/// The controller that Steam creates in place of the real ones.
const STEAM_VIRTUAL: (u16, u16) = (0x28de, 0x11ff);

/// What is known about something the system calls a joystick.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    pub vendor: u16,
    pub product: u16,
    /// Has the button that confirms.
    pub confirms: bool,
    /// Has a left stick or a directional pad.
    pub points: bool,
}

impl Device {
    /// Light controllers, virtual mice and others also present themselves as joysticks. None of
    /// them can be used to go around and confirm.
    pub fn is_controller(&self) -> bool {
        self.confirms && self.points
    }

    pub fn is_steam_virtual(&self) -> bool {
        (self.vendor, self.product) == STEAM_VIRTUAL
    }
}
