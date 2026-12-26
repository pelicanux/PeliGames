#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Route {
    Library,
    Install,
    AddonHub,
    Community,
    Discord,
    Donate,
    Membership,
    Settings,
    Game(usize),
    Welcome,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GameTab {
    Home,
    Addon,
    Overview,
    Options,
    Advanced,
    Reset,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingsPage {
    Interface,
    Protons,
    Covers,
    Connections,
    Storage,
    Tools,
}
impl SettingsPage {
    pub const ALL: [Self; 6] = [
        Self::Interface,
        Self::Protons,
        Self::Covers,
        Self::Connections,
        Self::Storage,
        Self::Tools,
    ];
}

/// Destinations of ModernShell buttons, including its contextual settings menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NavDestination {
    Page(Route),
    Settings(SettingsPage),
}
impl From<Route> for NavDestination {
    fn from(route: Route) -> Self {
        Self::Page(route)
    }
}
