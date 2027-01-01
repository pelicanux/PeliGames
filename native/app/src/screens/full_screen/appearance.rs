//! The panel with the themes of the launcher, its colors and what is behind the games.
use super::{
    Event, FullScreen,
    cards::banner_picture,
    line::{Line, choice},
    metrics::Metrics,
    tile::{self, Tile},
};
use crate::{
    state::Shell,
    widgets::{icons::icon_colored, palette, theme_sample::Lettering},
};
use gpui::{prelude::*, *};
use peligames_desktop::{
    chosen_image,
    full_screen::Background,
    interface::{Accent, InterfaceTheme},
    kept_picture::{self, Place},
};
use std::path::PathBuf;

const THEME: &str = "full-screen-theme-";
const ACCENT: &str = "full-screen-accent-";
const OWN_ACCENT: &str = "full-screen-accent-own";
const BACKGROUND: &str = "full-screen-background-";
pub(super) const JOIN: &str = "full-screen-join";
const PICK: &str = "full-screen-pick-picture";

const THEMES: [(&str, InterfaceTheme); 6] = [
    ("standard", InterfaceTheme::Standard),
    ("hackerman", InterfaceTheme::Hackerman),
    ("neon-wave", InterfaceTheme::NeonWave),
    ("pixel-valley", InterfaceTheme::PixelValley),
    ("cartridge", InterfaceTheme::Cartridge),
    ("sixteen-bits", InterfaceTheme::SixteenBits),
];
const BACKGROUNDS: [(&str, Background); 3] =
    [("game", Background::Game), ("theme", Background::Theme), ("picture", Background::Picture)];

#[derive(Clone, Copy, Debug)]
pub(crate) enum Change {
    Theme(InterfaceTheme),
    Accent(Accent),
    /// The color that the person made in the settings of the window.
    OwnAccent,
    Background(Background),
    /// Asks for a picture and puts it behind the games.
    Pick,
}

/// `lines` with the tiles, two in each. One that is left takes a line for itself.
fn pairs(lines: &mut Vec<Line>, tiles: impl IntoIterator<Item = Tile>) {
    let mut tiles = tiles.into_iter();
    loop {
        let row: Vec<_> = tiles.by_ref().take(2).collect();
        if row.is_empty() {
            return;
        }
        lines.push(Line::Tiles(row));
    }
}

/// The way to become a member, for who sees what only members have.
pub(super) fn invitation(s: &Shell, cx: &App) -> Option<Line> {
    let label = || s.i18n.section("social", "card_join");
    (!s.discord_entitled()).then(|| Line::Choice(choice(JOIN, "youtube", label(), cx)))
}

impl FullScreen {
    pub(super) fn appearance_lines(&self, s: &Shell, metrics: &Metrics, cx: &App) -> Vec<Line> {
        let text = |key: &str| s.i18n.section("full-screen", key);
        let theme = s.active_theme();
        let mut lines = vec![Line::Heading(text("theme"))];
        let lettering =
            Lettering { small: true, scale: metrics.scale * 0.9, logo: metrics.of(24.) };
        pairs(
            &mut lines,
            THEMES.map(|(id, value)| Tile {
                id: format!("{THEME}{id}").into(),
                picture: s.interface_samples.face(value, lettering, cx).into_any_element(),
                label: s.theme_name(value),
                chosen: value == theme,
                locked: value != InterfaceTheme::Standard && !s.discord_entitled(),
            }),
        );
        lines.extend(invitation(s, cx));
        let chosen = &s.preferences.interface;
        if theme == InterfaceTheme::Standard && !chosen.openrgb.enabled {
            lines.push(Line::Heading(text("color")));
            let own = chosen.own_accent;
            let ready = chosen.own_color().is_none();
            let ready = Accent::ALL.map(|accent| {
                let id = format!("{ACCENT}{}", accent.id());
                (id.into(), accent.color(), ready && accent == chosen.accent)
            });
            let own = (OWN_ACCENT.into(), own.color, chosen.own_color() == Some(own.color));
            lines.push(Line::Colors(ready.into_iter().chain([own]).collect()));
        }
        lines.push(Line::Heading(text("background")));
        let background = s.preferences.full_screen.background;
        pairs(
            &mut lines,
            BACKGROUNDS.map(|(id, value)| Tile {
                id: format!("{BACKGROUND}{id}").into(),
                picture: self.background_sample(s, value, metrics, cx),
                label: text(&format!("background_{id}")),
                chosen: value == background,
                locked: false,
            }),
        );
        if self.picture.is_some() {
            lines.push(Line::Choice(choice(PICK, "folder", text("other_picture"), cx)));
        }
        lines
    }

    /// How the background looks now with this choice.
    fn background_sample(
        &self,
        s: &Shell,
        background: Background,
        metrics: &Metrics,
        cx: &App,
    ) -> AnyElement {
        let colors = palette(cx);
        // What stands for a picture that there is not.
        let nothing = |icon| {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(colors.card2)
                .child(icon_colored(icon, rgb(colors.muted)).size(metrics.px(30.)))
                .into_any_element()
        };
        match background {
            Background::Theme => s.interface_samples.scene(s.active_theme()),
            Background::Game => self
                .library
                .focused_game()
                .and_then(|identity| s.game_index(&identity))
                .or_else(|| (!s.games.is_empty()).then_some(0))
                .and_then(|index| {
                    banner_picture(s, &s.games[index], px(0.), tile::picture_size(metrics))
                })
                .unwrap_or_else(|| nothing("menu-gamepad")),
            Background::Picture => match &self.picture {
                Some(path) => {
                    img(path.clone()).size_full().object_fit(ObjectFit::Cover).into_any_element()
                }
                None => nothing("plus-circle-outline"),
            },
        }
    }

    pub(super) fn dress(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let named = |prefix| id.strip_prefix(prefix);
        let find = |name: &str, all: &[(&str, Background)]| {
            all.iter().find(|(id, _)| *id == name).map(|(_, value)| *value)
        };
        let change = if let Some(name) = named(THEME) {
            THEMES.iter().find(|(id, _)| *id == name).map(|(_, theme)| Change::Theme(*theme))
        } else if id == OWN_ACCENT {
            Some(Change::OwnAccent)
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
            Change::OwnAccent => self.choose_own_accent(cx),
            Change::Background(background) => {
                self.preferences.full_screen.background = background;
                self.save_preferences(cx);
            }
            Change::Pick => self.pick_full_screen_picture(cx),
        }
    }

    fn pick_full_screen_picture(&mut self, cx: &mut Context<Self>) {
        self.pick_background(
            Place::FullScreen,
            |_, _| {},
            |shell, kept, cx| {
                if let Some(path) = kept {
                    shell.full_screen.update(cx, |screen, _| screen.picture = Some(path));
                    shell.preferences.full_screen.background = Background::Picture;
                    shell.save_preferences(cx);
                }
            },
            cx,
        );
    }

    /// Asks for a picture and keeps it for `place`. `reads` is called when there is one, and then
    /// `ends` with the kept file, if it could be kept.
    pub(crate) fn pick_background(
        &mut self,
        place: Place,
        reads: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        ends: impl FnOnce(&mut Self, Option<PathBuf>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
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
            let _ = this.update(cx, |shell, cx| {
                reads(shell, cx);
                cx.notify();
            });
            let saved = cx
                .background_executor()
                .spawn(async move {
                    services.keep_picture(place, &kept_picture::prepare(&path?)?)
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                if let Err(error) = &saved {
                    let source = shell.i18n.section("full-screen", "background");
                    shell.push_notice("error", Some(&source), error.clone(), None, cx);
                }
                let kept = saved.ok();
                if let Some(path) = &kept {
                    // The file has the same name as the one before, which may still be in memory.
                    ImageSource::from(path.clone()).remove_asset(cx);
                }
                ends(shell, kept, cx);
                cx.notify();
            });
        })
        .detach();
    }
}
