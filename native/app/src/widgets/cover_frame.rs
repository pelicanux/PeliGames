//! What some themes put around the covers and the banners.
use super::{palette, pixel, plastic};
use gpui::{prelude::*, *};
use peligames_desktop::interface::InterfaceTheme;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CoverFrame {
    Wood,
    Plastic,
}

impl CoverFrame {
    /// The one of the theme in use.
    pub fn of(cx: &App) -> Option<Self> {
        match palette(cx).theme {
            InterfaceTheme::PixelValley => Some(Self::Wood),
            InterfaceTheme::Cartridge => Some(Self::Plastic),
            _ => None,
        }
    }

    pub fn corner(self) -> Pixels {
        match self {
            Self::Wood => pixel::CORNER,
            Self::Plastic => plastic::CORNER,
        }
    }

    /// The finish of a card. Add `draw` as its last child.
    pub fn card<E: Styled>(self, card: E) -> E {
        match self {
            Self::Wood => pixel::card(card),
            Self::Plastic => plastic::card(card),
        }
    }

    /// `hover` goes from 0 to 1.
    pub fn draw(self, hover: f32) -> AnyElement {
        match self {
            Self::Wood => pixel::frame(hover).into_any_element(),
            Self::Plastic => plastic::frame(hover).into_any_element(),
        }
    }

    /// The finish of a control.
    pub fn button<E: Styled>(self, button: E) -> E {
        match self {
            Self::Wood => pixel::button(button),
            Self::Plastic => plastic::button(button),
        }
    }
}
