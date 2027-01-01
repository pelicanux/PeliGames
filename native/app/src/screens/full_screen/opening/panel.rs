//! The panel where the opening is chosen, heard or not, and seen again.
use super::super::{
    Event, FullScreen,
    line::{Line, choice},
};
use crate::state::Shell;
use gpui::*;
use peligames_desktop::{full_screen::OpeningChoice, opening::Opening};

pub(in super::super) const OPENINGS: &str = "full-screen-openings";
const OPENING: &str = "full-screen-opening-";
const SOUND: &str = "full-screen-opening-sound";
const SEE: &str = "full-screen-opening-see";

/// The ids of the choices, which are also the keys of their names.
const CHOICES: [(&str, &str, OpeningChoice); 6] = [
    ("cartridge", "floppy", OpeningChoice::One(Opening::Cartridge)),
    ("television", "opening-television", OpeningChoice::One(Opening::Television)),
    ("arcade", "menu-gamepad", OpeningChoice::One(Opening::Arcade)),
    ("flight", "effect-particles", OpeningChoice::One(Opening::Flight)),
    ("surprise", "bolt", OpeningChoice::Surprise),
    ("nothing", "effect-disabled", OpeningChoice::Nothing),
];

/// What the options say about the one that is chosen.
pub(in super::super) fn name(s: &Shell) -> String {
    let chosen = s.preferences.full_screen.opening;
    let id = CHOICES.iter().find(|(.., choice)| *choice == chosen).map_or("", |(id, ..)| *id);
    s.i18n.section("full-screen", &format!("opening_{id}"))
}

pub(in super::super) fn lines(s: &Shell, cx: &App) -> Vec<Line> {
    let text = |key: &str| s.i18n.section("full-screen", key);
    let chosen = &s.preferences.full_screen;
    let mut lines: Vec<_> = CHOICES
        .iter()
        .map(|(id, icon, value)| {
            let label = text(&format!("opening_{id}"));
            let mut line = choice(format!("{OPENING}{id}"), icon, label, cx);
            line.chosen = *value == chosen.opening;
            Line::Choice(line)
        })
        .collect();
    if chosen.opening != OpeningChoice::Nothing {
        lines.push(Line::Heading(String::new()));
        let mut sound = choice(SOUND, "connection-sound", text("opening_sound"), cx);
        sound.note = text(if chosen.opening_sound { "on" } else { "off" });
        lines.push(Line::Choice(sound));
        lines.push(Line::Choice(choice(SEE, "library-play", text("opening_see"), cx)));
    }
    lines
}

impl FullScreen {
    pub(in super::super) fn confirm_opening(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let change = match id {
            SOUND => Change::Sound,
            SEE => Change::See,
            id => {
                let name = id.strip_prefix(OPENING);
                let known = CHOICES.iter().find(|(id, ..)| Some(*id) == name);
                let Some((.., choice)) = known else { return false };
                Change::Choose(*choice)
            }
        };
        cx.emit(Event::Opening(change));
        // The opening has a sound of its own.
        id != SEE
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Change {
    Choose(OpeningChoice),
    Sound,
    See,
}

impl Shell {
    pub(in super::super) fn change_opening(&mut self, change: Change, cx: &mut Context<Self>) {
        let chosen = &mut self.preferences.full_screen;
        match change {
            Change::Choose(choice) => chosen.opening = choice,
            Change::Sound => chosen.opening_sound = !chosen.opening_sound,
            Change::See => return self.show_opening(cx),
        }
        self.save_preferences(cx);
    }
}
