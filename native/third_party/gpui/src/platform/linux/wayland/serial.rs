use collections::HashMap;

#[derive(Debug, Hash, PartialEq, Eq)]
pub(crate) enum SerialKind {
    DataDevice,
    InputMethod,
    MouseEnter,
    MousePress,
    KeyPress,
}

#[derive(Debug)]
struct SerialData {
    serial: u32,
    /// Position among the updates of every kind, to tell which one is the latest.
    order: u64,
}

#[derive(Debug)]
/// Helper for tracking of different serial kinds.
pub(crate) struct SerialTracker {
    serials: HashMap<SerialKind, SerialData>,
    updates: u64,
}

impl SerialTracker {
    pub fn new() -> Self {
        Self {
            serials: HashMap::default(),
            updates: 0,
        }
    }

    pub fn update(&mut self, kind: SerialKind, value: u32) {
        self.updates += 1;
        let order = self.updates;
        self.serials.insert(kind, SerialData { serial: value, order });
    }

    /// Returns the serial of the last key or mouse button the user pressed.
    ///
    /// A selection has to name the event that caused it, and a compositor may ignore
    /// one that names an event older than the current selection. Will return 0 if
    /// nothing was pressed yet.
    pub fn latest_press(&self) -> u32 {
        [SerialKind::KeyPress, SerialKind::MousePress]
            .iter()
            .filter_map(|kind| self.serials.get(kind))
            .max_by_key(|data| data.order)
            .map_or(0, |data| data.serial)
    }

    /// Returns the latest tracked serial of the provided [`SerialKind`]
    ///
    /// Will return 0 if not tracked.
    pub fn get(&self, kind: SerialKind) -> u32 {
        self.serials
            .get(&kind)
            .map(|serial_data| serial_data.serial)
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_press_is_the_last_key_or_button() {
        let mut serials = SerialTracker::new();
        assert_eq!(serials.latest_press(), 0);
        serials.update(SerialKind::KeyPress, 10);
        serials.update(SerialKind::MouseEnter, 11);
        assert_eq!(serials.latest_press(), 10);
        serials.update(SerialKind::MousePress, 12);
        assert_eq!(serials.latest_press(), 12);
        // Serials wrap around, so the order of arrival decides.
        serials.update(SerialKind::KeyPress, 3);
        assert_eq!(serials.latest_press(), 3);
        assert_eq!(serials.get(SerialKind::MousePress), 12);
    }
}
