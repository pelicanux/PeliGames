//! The color and the background that the person makes in the tab of the appearance.
use super::{
    InterfaceTab,
    tests::{Computer, click, console},
};
use crate::{state::Shell, widgets::palette};
use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px, size};
use peligames_desktop::{
    interface::{Accent, InterfaceTheme, Preferences, Scenery},
    kept_picture::Place,
};

fn appearance(
    name: &str,
    cx: &mut TestAppContext,
) -> (Entity<Shell>, &'static mut VisualTestContext) {
    let (shell, cx) = console(name, Computer::default(), cx);
    shell.update(cx, |shell, cx| shell.show_interface_tab(InterfaceTab::Appearance, cx));
    cx.simulate_resize(size(px(1280.), px(1600.)));
    cx.run_until_parked();
    (shell, cx)
}

fn saved(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Preferences {
    shell.read_with(cx, |shell, _| {
        peligames_desktop::preferences::read(shell.services.root()).unwrap().interface
    })
}

#[gpui::test]
fn a_color_is_dragged_in_the_palette_and_saved_when_released(cx: &mut TestAppContext) {
    let (shell, cx) = appearance("own-accent", cx);
    assert!(cx.debug_bounds("interface-own-accent").is_none());
    click(cx, "interface-accent-own");
    let before = saved(&shell, cx).own_accent;
    assert!(before.on);

    let hues = cx.debug_bounds("interface-own-accent-hues").unwrap();
    let shades = cx.debug_bounds("interface-own-accent-shades").unwrap();
    assert!(hues.size.width > px(300.) && shades.size.width > px(300.));
    let at = |share: f32| point(hues.left() + hues.size.width * share, hues.center().y);
    cx.simulate_mouse_down(at(0.1), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(at(0.5), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(saved(&shell, cx).own_accent, before, "it is not saved at each step");
    let shown = cx.update(|_, cx| palette(cx).accent);
    cx.simulate_mouse_up(at(0.5), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    let color = saved(&shell, cx).own_accent.color;
    assert_ne!(color, before.color);
    let [_, r, g, b] = color.to_be_bytes();
    assert!(r < g && g.abs_diff(b) < 4, "half of the hues is cyan: {color:06x}");
    assert_ne!(shown, Accent::Blue.color());

    click(cx, "interface-accent-green");
    let now = saved(&shell, cx);
    assert!(!now.own_accent.on && now.own_accent.color == color, "it stays for the next time");
    assert!(cx.debug_bounds("interface-own-accent").is_none());
}

#[gpui::test]
fn the_background_is_a_color_or_a_picture_only_in_the_standard_theme(cx: &mut TestAppContext) {
    let (shell, cx) = appearance("own-background", cx);
    let standard = cx.update(|_, cx| palette(cx).background);
    click(cx, "interface-background-color");
    assert_eq!(saved(&shell, cx).background.kind, Scenery::Color);
    assert!(cx.debug_bounds("interface-own-background-shades").is_some());
    assert_ne!(cx.update(|_, cx| palette(cx).background), standard);

    let picture = image::DynamicImage::new_rgb8(16, 9);
    shell.update(cx, |shell, _| {
        let path = shell.services.keep_picture(Place::Window, &picture).unwrap();
        shell.interface_runtime.picture.path = Some(path);
    });
    click(cx, "interface-background-picture");
    assert!(cx.debug_bounds("window-picture").is_some());
    assert!(cx.debug_bounds("interface-background-veil").is_some());
    assert!(cx.update(|_, cx| palette(cx).page_blur) > 0., "the panels blur a picture");

    shell.update(cx, |shell, cx| {
        crate::screens::community::made_up::entitle(shell, "youtube");
        shell.preferences.interface.theme = InterfaceTheme::Cartridge;
        shell.apply_interface_palette(cx);
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("window-picture").is_none(), "the other themes have their own");
}

#[gpui::test]
fn the_launcher_follows_a_color_of_the_picture_when_asked(cx: &mut TestAppContext) {
    let (shell, cx) = appearance("picture-colors", cx);
    assert_eq!(cx.update(|_, cx| palette(cx).page_blur), 0., "nothing to blur, no cost");
    let picture = image::RgbImage::from_fn(90, 90, |x, _| {
        image::Rgb(if x < 60 { [210, 40, 40] } else { [30, 180, 60] })
    });
    shell.update(cx, |shell, _| {
        let path = shell.services.keep_picture(Place::Window, &picture.into()).unwrap();
        shell.interface_runtime.picture.path = Some(path);
    });
    click(cx, "interface-background-picture");
    assert_eq!(saved(&shell, cx).own_color(), None, "it is only followed when asked");
    click(cx, "interface-picture-colors");
    let background = saved(&shell, cx).background;
    assert_eq!(background.accents.len(), 2);
    assert_eq!(background.accent, background.accents.first().copied());
    click(cx, "interface-picture-color-1");
    assert_eq!(saved(&shell, cx).own_color(), Some(background.accents[1]));
    click(cx, "interface-accent-green");
    let now = saved(&shell, cx);
    assert!(now.own_color().is_none() && now.accent == Accent::Green);
    click(cx, "interface-picture-colors");
    assert_eq!(saved(&shell, cx).own_color(), Some(background.accents[0]));
    click(cx, "interface-picture-colors");
    assert_eq!(saved(&shell, cx).own_color(), None);
}
