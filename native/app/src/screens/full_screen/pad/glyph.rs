//! The drawings of the buttons, in simple shapes made for the project.
use super::super::metrics::{Metrics, SMALL};
use crate::widgets::icons::icon_colored;
use gpui::{prelude::*, *};
use peligames_desktop::gamepad::ButtonStyle;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Glyph {
    Directional,
    LeftStick,
    RightStick,
    South,
    East,
    North,
    Start,
    LeftShoulder,
    RightShoulder,
}

impl Glyph {
    /// The button that does the same as a key of the hints. Leaving the mode has none: it is in
    /// the menu.
    pub fn of_key(key: &str) -> Option<Self> {
        Some(match key {
            "key_arrows" => Self::Directional,
            "key_enter" => Self::South,
            "key_escape" => Self::East,
            "key_f" => Self::North,
            "key_f10" => Self::Start,
            "key_q" => Self::LeftShoulder,
            "key_e" => Self::RightShoulder,
            "left_stick" => Self::LeftStick,
            "right_stick" => Self::RightStick,
            _ => return None,
        })
    }

    pub fn drawing(self, style: ButtonStyle) -> &'static str {
        match (self, style) {
            (Self::Directional, _) => "pad-directional",
            (Self::LeftStick, _) => "pad-stick-left",
            (Self::RightStick, _) => "pad-stick-right",
            (Self::Start, _) => "pad-menu",
            (Self::LeftShoulder, ButtonStyle::Xbox) => "pad-lb",
            (Self::RightShoulder, ButtonStyle::Xbox) => "pad-rb",
            (Self::LeftShoulder, ButtonStyle::PlayStation) => "pad-l1",
            (Self::RightShoulder, ButtonStyle::PlayStation) => "pad-r1",
            (Self::South, ButtonStyle::Xbox) => "pad-a",
            (Self::East, ButtonStyle::Xbox) => "pad-b",
            (Self::North, ButtonStyle::Xbox) => "pad-y",
            (Self::South, ButtonStyle::PlayStation) => "pad-cross",
            (Self::East, ButtonStyle::PlayStation) => "pad-circle",
            (Self::North, ButtonStyle::PlayStation) => "pad-triangle",
        }
    }

    pub fn element(self, style: ButtonStyle, ink: Rgba, metrics: &Metrics) -> Div {
        let drawing = self.drawing(style);
        div()
            .debug_selector(move || format!("full-screen-{drawing}"))
            .flex_shrink_0()
            .child(icon_colored(drawing, ink).size(metrics.px(SMALL * 2.)))
    }
}
