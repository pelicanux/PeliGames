//! What some themes put around the covers and the banners.
use super::{
    palette, pixel,
    plastic::{self, Mould},
};
use gpui::{prelude::*, *};
use peligames_desktop::interface::InterfaceTheme;

#[derive(Clone, Copy)]
pub enum CoverFrame {
    Wood,
    Plastic(&'static Mould),
}

impl CoverFrame {
    /// The one of the theme in use.
    pub fn of(cx: &App) -> Option<Self> {
        match palette(cx).theme {
            InterfaceTheme::PixelValley => Some(Self::Wood),
            InterfaceTheme::Cartridge => Some(Self::Plastic(&plastic::CARTRIDGE)),
            InterfaceTheme::SixteenBits => Some(Self::Plastic(&plastic::CONSOLE)),
            _ => None,
        }
    }

    pub fn corner(self) -> Pixels {
        match self {
            Self::Wood => pixel::CORNER,
            Self::Plastic(_) => plastic::CORNER,
        }
    }

    /// The finish of a card. Add `draw` as its last child.
    pub fn card<E: Styled>(self, card: E) -> E {
        match self {
            Self::Wood => pixel::card(card),
            Self::Plastic(mould) => plastic::card(card, mould),
        }
    }

    /// `hover` goes from 0 to 1.
    pub fn draw(self, hover: f32) -> AnyElement {
        match self {
            Self::Wood => pixel::frame(hover).into_any_element(),
            Self::Plastic(mould) => plastic::frame(mould, hover).into_any_element(),
        }
    }

    /// What is along the foot of the bar at the top of the window.
    pub fn bands(self) -> Option<AnyElement> {
        match self {
            Self::Wood => None,
            Self::Plastic(mould) => Some(plastic::bands(mould).into_any_element()),
        }
    }

    /// The finish of a control.
    pub fn button<E: Styled>(self, button: E) -> E {
        match self {
            Self::Wood => pixel::button(button),
            Self::Plastic(mould) => plastic::button(button, mould),
        }
    }
}
