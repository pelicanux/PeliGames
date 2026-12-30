//! The panel with the themes of the launcher, its colors and what is behind the games.
use super::{Event, FullScreen, metrics::Metrics, line::{Choice, Line}};
use crate::{
    state::Shell,
    widgets::{icons::icon_colored, palette},
};
use gpui::{prelude::*, *};
use peligames_desktop::{
    chosen_image,
    full_screen::{Background, picture},
    interface::{Accent, InterfaceTheme},
};

const THEME: &str = "full-screen-theme-";
const ACCENT: &str = "full-screen-accent-";
const BACKGROUND: &str = "full-screen-background-";
const PICK: &str = "full-screen-pick-picture";

const THEMES: [(&str, InterfaceTheme); 4] = [
    ("standard", InterfaceTheme::Standard),
    ("hackerman", InterfaceTheme::Hackerman),
    ("neon-wave", InterfaceTheme::NeonWave),
    ("pixel-valley", InterfaceTheme::PixelValley),
];
const BACKGROUNDS: [(&str, Background); 3] = [
    ("game", Background::Game),
    ("theme", Background::Theme),
    ("picture", Background::Picture),
];

#[derive(Clone, Copy, Debug)]
pub(crate) enum Change {
    Theme(InterfaceTheme),
    Accent(Accent),
    Background(Background),
    /// Asks for a picture and puts it behind the games.
    Pick,
}

pub(super) fn lines(shell: &Shell, picture: bool, metrics: &Metrics, cx: &App) -> Vec<Line> {
    let text = |key: &str| shell.i18n.section("full-screen", key);
    let choice = |id: String, icon: &str, label, note, chosen| Line::Choice(Choice {
        id: id.into(),
        icon: icon_colored(icon, rgb(palette(cx).text)).size(metrics.px(20.)).into_any_element(),
        label,
        note,
        chosen,
        busy: None,
    });
    let theme = shell.active_theme();
    let mut lines = vec![Line::Heading(text("theme"))];
    lines.extend(THEMES.map(|(id, value)| {
        let locked = value != InterfaceTheme::Standard && !shell.discord_entitled();
        let note = if locked { text("members") } else { String::new() };
        choice(format!("{THEME}{id}"), "interface-image", shell.theme_name(value), note, value == theme)
    }));
    let chosen = &shell.preferences.interface;
    if theme == InterfaceTheme::Standard && !chosen.openrgb.enabled {
        lines.push(Line::Heading(text("color")));
        lines.push(Line::Colors(
            Accent::ALL
                .map(|accent| {
                    let id = format!("{ACCENT}{}", accent.id());
                    (id.into(), accent.color(), accent == chosen.accent)
                })
                .to_vec(),
        ));
    }
    lines.push(Line::Heading(text("background")));
    let background = shell.preferences.full_screen.background;
    lines.extend(BACKGROUNDS.map(|(id, value)| {
        let label = text(&format!("background_{id}"));
        let icon = if value == Background::Game { "menu-gamepad" } else { "interface-image" };
        choice(format!("{BACKGROUND}{id}"), icon, label, String::new(), value == background)
    }));
    if picture {
        lines.push(choice(PICK.into(), "folder", text("other_picture"), String::new(), false));
    }
    lines
}

impl FullScreen {
    pub(super) fn dress(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let named = |prefix| id.strip_prefix(prefix);
        let find = |name: &str, all: &[(&str, Background)]| {
            all.iter().find(|(id, _)| *id == name).map(|(_, value)| *value)
        };
        let change = if let Some(name) = named(THEME) {
            THEMES.iter().find(|(id, _)| *id == name).map(|(_, theme)| Change::Theme(*theme))
        } else if let Some(name) = named(ACCENT) {
            Accent::ALL.into_iter().find(|accent| accent.id() == name).map(Change::Accent)
        } else if let Some(name) = named(BACKGROUND) {
            find(name, &BACKGROUNDS).map(|background| match background {
                Background::Picture if self.picture.is_none() => Change::Pick,
                background => Change::Background(background),
            })
        } else {
            (id == PICK).then_some(Change::Pick)
        };
        let known = change.is_some();
        if let Some(change) = change {
            cx.emit(Event::Dress(change));
        }
        known
    }

    /// The picture of the person over the background of the theme.
    pub(super) fn picture_layer(&self, cx: &App) -> Option<Div> {
        let shell = self.shell.upgrade()?;
        let chosen = shell.read(cx).preferences.full_screen.background == Background::Picture;
        let path = self.picture.clone().filter(|_| chosen)?;
        // For the texts, which have no veil of their own.
        let veil = Hsla::from(rgb(palette(cx).background)).opacity(0.55);
        Some(
            div()
                .debug_selector(|| "full-screen-picture".into())
                .absolute()
                .inset_0()
                .overflow_hidden()
                .child(img(path).size_full().object_fit(ObjectFit::Cover))
                .child(div().absolute().inset_0().bg(veil)),
        )
    }
}

impl Shell {
    pub(super) fn dress_full_screen(
        &mut self,
        change: Change,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match change {
            Change::Theme(theme) => {
                if theme != InterfaceTheme::Standard && !self.discord_entitled() {
                    let message = self.pref_text("exclusiveThemesHint");
                    self.push_notice("info", None, message, None, cx);
                } else {
                    self.choose_theme(theme, window, cx);
                }
            }
            Change::Accent(accent) => self.choose_accent(accent, cx),
            Change::Background(background) => {
                self.preferences.full_screen.background = background;
                self.save_preferences(cx);
            }
            Change::Pick => self.pick_full_screen_picture(cx),
        }
    }

    fn pick_full_screen_picture(&mut self, cx: &mut Context<Self>) {
        let text = |key: &str| self.i18n.section("full-screen", key);
        let patterns = chosen_image::PATTERNS.map(str::to_owned).to_vec();
        let picker = cx.prompt_for_paths(PathPromptOptions {
            file_filter: Some((text("pictures").into(), patterns)),
            files: true,
            directories: false,
            multiple: false,
            accept_label: Some(text("use_picture").into()),
            title: Some(text("choose_picture").into()),
        });
        let services = self.services.clone();
        cx.spawn(async move |this, cx| {
            let path = match picker.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next().map(Ok),
                Ok(Err(error)) => Some(Err(error.to_string())),
                _ => None,
            };
            let Some(path) = path else {
                return;
            };
            let saved = cx
                .background_executor()
                .spawn(async move { services.save_full_screen_picture(&picture::prepare(&path?)?) })
                .await;
            let _ = this.update(cx, |shell, cx| match saved {
                Ok(path) => {
                    // The file has the same name as the one before, which may still be in memory.
                    ImageSource::from(path.clone()).remove_asset(cx);
                    shell.full_screen.update(cx, |screen, _| screen.picture = Some(path));
                    shell.preferences.full_screen.background = Background::Picture;
                    shell.save_preferences(cx);
                }
                Err(error) => {
                    let source = shell.i18n.section("full-screen", "background");
                    shell.push_notice("error", Some(&source), error, None, cx);
                }
            });
        })
        .detach();
    }
}
