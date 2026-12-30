//! Window buttons of the exclusive themes; values from titlebarControls.css.
use super::category_rail::mix_hsla;
use gpui::{prelude::*, *};
use peligames_desktop::interface::InterfaceTheme;

const RADIUS: f32 = 8.;

/// The finish of one button at a point of its hover transition.
pub struct Finish {
    theme: InterfaceTheme,
    pub ink: Hsla,
    background: [Hsla; 2],
    border: Hsla,
    top_edge: Hsla,
    glow: BoxShadow,
    base: BoxShadow,
    /// Displacement while hovered and while pressed.
    lift: f32,
    press: f32,
}

impl Finish {
    /// `None` for the standard theme. `hover` goes from 0 to 1; `still` removes the movement.
    pub fn new(theme: InterfaceTheme, id: &str, hover: f32, still: bool) -> Option<Self> {
        let mix = |rest: Hsla, hot: Hsla| mix_hsla(rest, hot, hover);
        let color = |value: u32| Hsla::from(rgb(value));
        let shadow = |y: f32, blur: f32, color: Hsla| BoxShadow {
            color,
            offset: point(px(0.), px(y)),
            blur_radius: px(blur),
            spread_radius: px(0.),
        };
        let press = if still { 0. } else { 1. };
        match theme {
            InterfaceTheme::Standard => None,
            InterfaceTheme::Hackerman => {
                let (hot, ink, border, glow) = if id == "close" {
                    (0x332018, 0xffd0a6, 0xc19566, rgba(0xc195662e))
                } else {
                    (0x123820, 0xbcffd0, 0x71d493, rgba(0x4abd6b33))
                };
                let border = mix(color(0x326343), color(border));
                Some(Self {
                    theme,
                    ink: mix(color(0x8bd6a0), color(ink)),
                    background: [mix(color(0x07130c), color(hot)); 2],
                    border,
                    top_edge: border,
                    glow: shadow(0., 8., Hsla::from(glow).opacity(hover)),
                    base: shadow(1., 0., color(0x010603).opacity(1. - hover)),
                    lift: 0.,
                    press,
                })
            }
            InterfaceTheme::PixelValley
            | InterfaceTheme::Cartridge
            | InterfaceTheme::SixteenBits => {
                let close = id == "close";
                let ([rest, hot], edge, shade) = match theme {
                    InterfaceTheme::PixelValley => {
                        ([0x6b4529, if close { 0xc4513a } else { 0xb9824a }], 0x3b2418, 0x1a0f08)
                    }
                    InterfaceTheme::SixteenBits => {
                        ([0x6d6982, if close { 0xb8405a } else { 0x5b4a9c }], 0x4a4662, 0x8f8ba2)
                    }
                    _ => ([0x4a4658, if close { 0xe2504f } else { 0x3f7fe0 }], 0x17151e, 0x0c0a12),
                };
                Some(Self {
                    theme,
                    ink: color(0xfff1d6),
                    background: [mix(color(rest), color(hot)); 2],
                    border: color(edge),
                    top_edge: color(edge),
                    glow: shadow(0., 0., transparent_black()),
                    base: shadow(2., 0., color(shade)),
                    lift: 0.,
                    press: press * 2.,
                })
            }
            InterfaceTheme::NeonWave => {
                let ink = color(match id {
                    "maximize" => 0x88ded6,
                    "close" => 0xff9ba8,
                    _ => 0xc4a1ff,
                });
                let (top, bottom, hot_ink) = if id == "close" {
                    (0x823e59, 0x55273d, white())
                } else {
                    (0x43305e, 0x2a213d, ink)
                };
                Some(Self {
                    theme,
                    ink: mix(ink, hot_ink),
                    background: [
                        mix(rgba(0x2a213ff0).into(), color(top)),
                        mix(rgba(0x161422fa).into(), color(bottom)),
                    ],
                    border: ink.opacity(0.42 + 0.58 * hover),
                    top_edge: ink.opacity(0.7 + 0.3 * hover),
                    glow: shadow(0., 9., ink.opacity(0.26 * hover)),
                    base: shadow(2. + hover, 0., color(0x080911)),
                    lift: if still { 0. } else { -hover },
                    press: press * 2.,
                })
            }
        }
    }

    pub fn apply(self, button: Stateful<Div>) -> Stateful<Div> {
        let [top, bottom] = self.background;
        let (press, theme) = (self.press, self.theme);
        let (border, top_edge) = (self.border, self.top_edge);
        button
            .rounded(px(RADIUS))
            .border_1()
            .border_color(border)
            .bg(linear_gradient(
                180.,
                linear_color_stop(top, 0.),
                linear_color_stop(bottom, 1.),
            ))
            .shadow(vec![self.base, self.glow])
            .top(px(self.lift))
            .active(move |style| style.top(px(press)))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        match theme {
                            InterfaceTheme::NeonWave => {
                                paint_keycap(bounds, border, top_edge, window)
                            }
                            InterfaceTheme::Hackerman => paint_terminal(bounds, window),
                            InterfaceTheme::Standard
                            | InterfaceTheme::PixelValley
                            | InterfaceTheme::Cartridge
                            | InterfaceTheme::SixteenBits => {}
                        }
                    },
                )
                .absolute()
                .top(px(-1.))
                .left(px(-1.))
                .right(px(-1.))
                .bottom(px(-1.)),
            )
    }
}

/// Lighter upper edge, and the light and shade that make the key look raised.
fn paint_keycap(bounds: Bounds<Pixels>, border: Hsla, top_edge: Hsla, window: &mut Window) {
    let strip = |x: f32, y: f32, width: Pixels, height: Pixels| {
        Bounds::new(bounds.origin + point(px(x), px(y)), size(width, height))
    };
    let (width, height) = (bounds.size.width, bounds.size.height);
    let inner = width - px(RADIUS * 2.);
    if top_edge.a > border.a {
        // The straight part of the edge; the corners keep the color of the sides.
        let extra = (top_edge.a - border.a) / (1. - border.a).max(0.01);
        window.paint_quad(fill(strip(RADIUS, 0., inner, px(1.)), top_edge.opacity(extra)));
    }
    let side = height - px(RADIUS * 2.);
    let (light, shade) = (white().opacity(0.1), black().opacity(0.32));
    window.paint_quad(fill(strip(RADIUS, 1., inner, px(1.)), light));
    window.paint_quad(fill(strip(1., RADIUS, px(1.), side), light));
    let floor = f32::from(height) - 3.;
    window.paint_quad(fill(strip(RADIUS, floor, inner, px(2.)), shade));
    window.paint_quad(fill(strip(f32::from(width) - 2., RADIUS, px(1.), side), shade));
}

/// Terminal scanlines, one pixel in four from the bottom, and a faint inner frame.
fn paint_terminal(bounds: Bounds<Pixels>, window: &mut Window) {
    let height = f32::from(bounds.size.height);
    let mut y = height - 2.;
    while y >= 1. {
        // Shorter near the ends, to stay inside the rounded corners.
        let inset = if y < 3. || y > height - 4. { 4. } else { 1. };
        let line = Bounds::new(
            bounds.origin + point(px(inset), px(y)),
            size(bounds.size.width - px(inset * 2.), px(1.)),
        );
        window.paint_quad(fill(line, rgba(0x64cc7d09)));
        y -= 4.;
    }
    let frame = Bounds::new(
        bounds.origin + point(px(1.), px(1.)),
        bounds.size - size(px(2.), px(2.)),
    );
    window.paint_quad(quad(
        frame,
        px(RADIUS - 1.),
        transparent_black(),
        px(2.),
        rgba(0x3d915412),
        BorderStyle::Solid,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn only_exclusive_themes_change_the_window_buttons() {
        assert!(Finish::new(InterfaceTheme::Standard, "close", 0., false).is_none());
        let terminal = Finish::new(InterfaceTheme::Hackerman, "minimize", 0., false).unwrap();
        assert_eq!(terminal.ink, mix_hsla(rgb(0x8bd6a0).into(), white(), 0.));
        let close = Finish::new(InterfaceTheme::NeonWave, "close", 1., false).unwrap();
        assert_eq!((close.lift, close.press), (-1., 2.));
    }

    #[core::prelude::v1::test]
    fn reduced_motion_keeps_the_buttons_in_place() {
        for theme in [
            InterfaceTheme::Hackerman,
            InterfaceTheme::NeonWave,
            InterfaceTheme::PixelValley,
            InterfaceTheme::Cartridge,
            InterfaceTheme::SixteenBits,
        ] {
            let button = Finish::new(theme, "close", 1., true).unwrap();
            assert_eq!((button.lift, button.press), (0., 0.));
        }
    }
}
