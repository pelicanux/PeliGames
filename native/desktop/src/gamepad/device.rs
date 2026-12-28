//! Which devices are controllers, and which of them are read.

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

    fn is_steam_virtual(&self) -> bool {
        (self.vendor, self.product) == STEAM_VIRTUAL
    }
}

/// Whether `device` is read, given everything connected. Opened by Steam, the launcher receives
/// each press from the virtual controller and maybe also from the real one: only one can count.
pub(super) fn is_read(device: &Device, all: &[&Device], from_steam: bool) -> bool {
    let virtual_one = from_steam
        && all.iter().any(|other| other.is_controller() && other.is_steam_virtual());
    device.is_controller() && device.is_steam_virtual() == virtual_one
}
