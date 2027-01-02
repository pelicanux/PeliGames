//! The panel of the themes, the colors and the background.
use super::*;
use crate::screens::appimage::tests::click;
use peligames_desktop::{
    full_screen::Background,
    interface::{Accent, InterfaceTheme, Scenery},
    kept_picture::Place,
};

const PANEL: &str = "full-screen-side-appearance";
const PICTURE: &str = "full-screen-picture";

#[gpui::test]
fn colors_and_background_change_at_once_and_are_remembered(cx: &mut TestAppContext) {
    let banner = std::env::temp_dir().join(format!("peligames-banner-{}.png", std::process::id()));
    image::RgbImage::new(46, 24).save(&banner).unwrap();
    let mut games = games(6, 2);
    games[0].banner_url = Some(banner.to_string_lossy().into_owned());
    let mut mode = Mode::open("full-screen-appearance", games, cx);
    // Without the way to become a member, the backgrounds are seen at once.
    mode.change(|shell, _| crate::screens::community::made_up::entitle(shell, "youtube"));
    assert!(mode.shows("spotlight-PeliGames:/fixture/0"));
    click(mode.cx, "full-screen-appearance");
    assert!(mode.shows(PANEL));
    click(mode.cx, "full-screen-accent-green");
    click(mode.cx, "full-screen-background-theme");
    mode.settle();
    assert!(!mode.shows("spotlight-PeliGames:/fixture/0"));
    let saved = mode.shell.read_with(mode.cx, |shell, _| shell.services.preferences().unwrap());
    assert_eq!(saved.interface.accent, Accent::Green);
    assert_eq!(saved.full_screen.background, Background::Theme);

    assert!(!mode.shows("full-screen-pick-picture"), "there is no picture to change");
    let picture = image::DynamicImage::new_rgb8(16, 9);
    mode.change(|shell, cx| {
        let path = shell.services.keep_picture(Place::FullScreen, &picture).unwrap();
        shell.full_screen.update(cx, |screen, _| screen.picture = Some(path));
    });
    // It is under what is seen at once.
    mode.press("down");
    mode.settle();
    click(mode.cx, "full-screen-background-picture");
    assert!(mode.shows(PICTURE) && mode.shows("full-screen-pick-picture"));
    mode.press("escape f11");
    mode.wait(1_000);
    mode.press("f11");
    assert!(mode.shows(PICTURE), "it is there the next time");
}

#[gpui::test]
fn a_theme_of_the_members_says_so_and_stays_closed_to_the_others(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-appearance-members", games(6, 0), cx);
    mode.change(|shell, _| shell.connections.benefits_checked = true);
    click(mode.cx, "full-screen-appearance");
    click(mode.cx, "full-screen-theme-hackerman");
    assert!(mode.shows("full-screen-notice"));
    assert!(mode.shows("full-screen-join"));
    let theme = mode.shell.read_with(mode.cx, |shell, _| shell.active_theme());
    assert_eq!(theme, InterfaceTheme::Standard);
}

/// The cover in focus is seen through: another picture under it would show too.
#[gpui::test]
fn the_picture_of_the_window_is_not_under_the_cover_in_focus(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-one-picture", games(6, 2), cx);
    mode.change(|shell, _| {
        let picture = image::DynamicImage::new_rgb8(16, 9);
        let path = shell.services.keep_picture(Place::Window, &picture).unwrap();
        shell.interface_runtime.picture.path = Some(path);
        shell.preferences.interface.background.kind = Scenery::Picture;
    });
    assert!(!mode.shows("window-picture"));
    mode.change(|shell, _| shell.preferences.full_screen.background = Background::Theme);
    assert!(mode.shows("window-picture"));
}
