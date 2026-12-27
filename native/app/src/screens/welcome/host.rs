//! What the shell does about the tour: when it opens and where its buttons lead.
use super::{Destination, Event, Tour};
use crate::{
    navigation::{NavDestination, Route, SettingsPage},
    screens::appimage::Integration,
    state::Shell,
};
use gpui::*;
use peligames_desktop::preferences::Preferences;

pub(crate) fn attach(
    appimage: &Entity<Integration>,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> Entity<Tour> {
    let tour = cx.new(|cx| Tour::new(appimage.clone(), cx));
    cx.observe(&tour, |_, _, cx| cx.notify()).detach();
    cx.subscribe_in(&tour, window, |shell, _, event, _, cx| match event {
        Event::Started => shell.start_from_welcome(cx),
        Event::Left(destination) => shell.leave_welcome(*destination, cx),
        Event::Language(language) => shell.select_language(language, cx),
    })
    .detach();
    tour
}

/// What opens over the launcher by itself.
#[derive(Debug, PartialEq, Eq)]
struct Greeting {
    welcome: bool,
    install: bool,
}

impl Greeting {
    /// A game asked for by a shortcut is not covered by anything.
    fn new(preferences: &Preferences, opens_game: bool) -> Self {
        Self {
            welcome: !opens_game && !preferences.welcome_completed,
            install: !opens_game && !preferences.appimage_prompt_dismissed,
        }
    }
}

impl Shell {
    pub(crate) fn greet(&mut self, opens_game: bool, cx: &mut Context<Self>) {
        let greeting = Greeting::new(&self.preferences, opens_game);
        if greeting.install {
            self.appimage.update(cx, |appimage, cx| appimage.ask(cx));
        }
        if greeting.welcome {
            self.open_welcome(cx);
        }
    }

    pub(crate) fn open_welcome(&mut self, cx: &mut Context<Self>) {
        self.welcome.update(cx, |tour, cx| tour.show(cx));
    }

    pub(crate) fn complete_welcome(&mut self, cx: &mut Context<Self>) {
        if !self.preferences.welcome_completed {
            self.preferences.welcome_completed = true;
            self.save_preferences(cx);
        }
    }

    /// The first start explains the Add-on Hub; later ones go to the library.
    fn start_from_welcome(&mut self, cx: &mut Context<Self>) {
        self.complete_welcome(cx);
        let chose_addons = self
            .hub
            .overview
            .as_ref()
            .is_some_and(|overview| overview.state.selection_completed);
        if chose_addons {
            self.navigate(Route::Library, cx);
        } else {
            self.navigate(Route::AddonHub, cx);
            self.hub.guide = self.route == Route::AddonHub;
        }
    }

    fn leave_welcome(&mut self, destination: Destination, cx: &mut Context<Self>) {
        self.complete_welcome(cx);
        let target = match destination {
            Destination::AddonHub => Route::AddonHub.into(),
            Destination::Install => Route::Install.into(),
            Destination::Library => Route::Library.into(),
            Destination::Matrix => Route::Community.into(),
            Destination::Storage => NavDestination::Settings(SettingsPage::Storage),
            Destination::Interface => NavDestination::Settings(SettingsPage::Interface),
            Destination::Connections => NavDestination::Settings(SettingsPage::Connections),
            Destination::AppImageSettings => NavDestination::Settings(SettingsPage::Tools),
        };
        self.activate_navigation(target, cx);
        let arrived = self.route == Route::Settings && self.settings_page == SettingsPage::Tools;
        if destination == Destination::AppImageSettings && arrived {
            self.maintenance.show_appimage();
        }
    }

    pub(crate) fn welcome_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let language = self
            .preferences
            .language_selection
            .as_deref()
            .unwrap_or(&self.preferences.language);
        let (layer, retired) = self.welcome.update(cx, |tour, cx| {
            let layer = tour
                .is_open()
                .then(|| tour.layer(&self.i18n, language, window, cx));
            (layer, tour.art.take_retired())
        });
        self.retired_images.extend(retired);
        layer
    }
}

#[cfg(test)]
mod tests {
    use super::Greeting;
    use peligames_desktop::preferences::Preferences;

    #[test]
    fn the_launcher_greets_until_the_person_answers() {
        let mut preferences = Preferences::default();
        let greeting = |preferences: &Preferences, game| {
            let greeting = Greeting::new(preferences, game);
            (greeting.welcome, greeting.install)
        };
        assert_eq!(greeting(&preferences, false), (true, true));
        assert_eq!(greeting(&preferences, true), (false, false));
        preferences.welcome_completed = true;
        assert_eq!(greeting(&preferences, false), (false, true));
        preferences.appimage_prompt_dismissed = true;
        assert_eq!(greeting(&preferences, false), (false, false));
    }
}
