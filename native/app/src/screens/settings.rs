use crate::{navigation::*, state::Shell};
use gpui::{prelude::*, *};
impl Shell {
    pub fn settings_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.settings_page {
            SettingsPage::Tools => self.maintenance_screen(cx),
            SettingsPage::Connections => self.connections_screen(window, cx),
            SettingsPage::Protons => self.protons_screen(window, cx),
            SettingsPage::Interface => self.interface_screen(window, cx),
            SettingsPage::Covers => self.covers_screen(window, cx),
            SettingsPage::Storage => self.disks_screen(window, cx),
        }
    }
}
