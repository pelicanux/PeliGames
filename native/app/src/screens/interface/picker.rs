//! The palette with every color: the shades of one hue, the hues under them and the code.
use super::*;
use crate::widgets::input::TextInput;
use peligames_desktop::color::{self, Hsv};
use std::{cell::Cell, rc::Rc};

const KNOB: f32 = 16.;
/// Darker than this is not seen as a color.
const DARKEST: f32 = 0.3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Shades,
    Hues,
}

pub struct Picker {
    bounds: [Rc<Cell<Bounds<Pixels>>>; 2],
    focus: [FocusHandle; 2],
    code: Entity<TextInput>,
    /// What was chosen, as a gray does not say its hue.
    chosen: Option<Hsv>,
    dragging: Option<Part>,
}

impl Picker {
    pub fn new(cx: &mut App) -> Self {
        Self {
            bounds: Default::default(),
            focus: std::array::from_fn(|_| cx.focus_handle()),
            code: cx.new(|cx| {
                let mut input = TextInput::new("#169BFF", cx);
                input.compact_chrome = true;
                input.compact_font_size = 13.;
                input.set_max_len(Some(7));
                input
            }),
            chosen: None,
            dragging: None,
        }
    }
}

/// From the left, a color with no saturation to the whole one, and darker towards the bottom.
fn shades(hue: f32) -> [Div; 2] {
    let whole = Hsv { hue, saturation: 1., value: 1. }.rgb();
    let layer = |angle, from: Hsla, to: Hsla| {
        let stops = (linear_color_stop(from, 0.), linear_color_stop(to, 1.));
        div().absolute().inset_0().bg(linear_gradient(angle, stops.0, stops.1))
    };
    [
        layer(90., white(), rgb(whole).into()),
        layer(180., black().opacity(0.), black().opacity(1. - DARKEST)),
    ]
}

fn hues() -> Div {
    let color = |index: usize| {
        let hue = index as f32 * 60. % 360.;
        rgb(Hsv { hue, saturation: 1., value: 1. }.rgb())
    };
    div().absolute().inset_0().flex().children((0..6).map(|index| {
        let stops = (linear_color_stop(color(index), 0.), linear_color_stop(color(index + 1), 1.));
        div().flex_1().h_full().bg(linear_gradient(90., stops.0, stops.1))
    }))
}

fn knob(x: f32, y: f32, color: u32) -> Div {
    div()
        .absolute()
        .left(relative(x))
        .top(relative(y))
        .ml(px(-KNOB / 2.))
        .mt(px(-KNOB / 2.))
        .size(px(KNOB))
        .rounded_full()
        .border_2()
        .border_color(white())
        .bg(rgb(color))
        .shadow(vec![BoxShadow {
            color: black().opacity(0.55),
            offset: point(px(0.), px(1.)),
            blur_radius: px(4.),
            spread_radius: px(0.),
        }])
}

impl Shell {
    fn picked(&self) -> Hsv {
        let color = self.preferences.interface.own_accent.color;
        let kept = self.interface_runtime.picker.chosen;
        let chosen = kept.filter(|chosen| chosen.rgb() == color).unwrap_or_else(|| Hsv::of(color));
        Hsv { value: chosen.value.max(DARKEST), ..chosen }
    }

    /// Shows a color at once. It is saved apart, for a drag to be saved only at its end.
    fn pick(&mut self, color: Hsv, cx: &mut Context<Self>) {
        self.interface_runtime.picker.chosen = Some(color);
        self.preferences.interface.own_accent.color = color.rgb();
        self.write_color_code(cx);
        self.apply_interface_palette(cx);
    }

    /// Puts the code of the color in its field.
    fn write_color_code(&mut self, cx: &mut Context<Self>) {
        let color = self.preferences.interface.own_accent.color;
        let code = self.interface_runtime.picker.code.clone();
        if color::parse(&code.read(cx).content) != Some(color) {
            code.update(cx, |input, cx| input.set_content(format!("#{color:06X}"), cx));
        }
    }

    /// Follows what is written in the field of the code.
    pub(crate) fn watch_color_code(&mut self, cx: &mut Context<Self>) {
        self.write_color_code(cx);
        let watch = cx.observe(&self.interface_runtime.picker.code, |s, code, cx| {
            let Some(color) = color::parse(&code.read(cx).content) else {
                return;
            };
            if color != s.preferences.interface.own_accent.color {
                s.interface_runtime.picker.chosen = None;
                s.update_interface(|p| p.own_accent.color = color, cx);
            }
        });
        self._subscriptions.push(watch);
    }

    pub(super) fn drag_color(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(part) = self.interface_runtime.picker.dragging else {
            return;
        };
        let bounds = self.interface_runtime.picker.bounds[part as usize].get();
        if bounds.is_empty() {
            return;
        }
        let at = position - bounds.origin;
        let share = |at: Pixels, whole: Pixels| (at / whole).clamp(0., 1.);
        let (x, y) = (share(at.x, bounds.size.width), share(at.y, bounds.size.height));
        let mut color = self.picked();
        match part {
            Part::Hues => color.hue = x * 359.9,
            Part::Shades => {
                color.saturation = x;
                color.value = 1. - y * (1. - DARKEST);
            }
        }
        self.pick(color, cx);
    }

    pub(super) fn finish_color(&mut self, cx: &mut Context<Self>) {
        if self.interface_runtime.picker.dragging.take().is_some() {
            // The chosen color is already in the preferences.
            self.update_interface(|_| (), cx);
        }
    }

    fn color_key(&mut self, part: Part, key: &str, cx: &mut Context<Self>) -> bool {
        let (x, y) = match key {
            "left" => (-1., 0.),
            "right" => (1., 0.),
            "up" => (0., 1.),
            "down" => (0., -1.),
            _ => return false,
        };
        let mut color = self.picked();
        match part {
            Part::Hues => color.hue = (color.hue + 4. * (x + y)).rem_euclid(360.),
            Part::Shades => {
                color.saturation = (color.saturation + 0.03 * x).clamp(0., 1.);
                color.value = (color.value + 0.02 * y).clamp(DARKEST, 1.);
            }
        }
        self.pick(color, cx);
        self.update_interface(|_| (), cx);
        true
    }

    fn color_area(&self, part: Part, height: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let picker = &self.interface_runtime.picker;
        let color = self.picked();
        let id = match part {
            Part::Shades => "interface-own-accent-shades",
            Part::Hues => "interface-own-accent-hues",
        };
        let accent = rgb(palette(cx).accent);
        let radius = px(if part == Part::Hues { height / 2. } else { 10. });
        let ground = div().absolute().inset_0().rounded(radius).clip_corners();
        div()
            .id(id)
            .debug_selector(move || id.into())
            .relative()
            .h(px(height))
            .rounded(radius)
            .cursor_pointer()
            .child(match part {
                Part::Shades => ground.children(shades(color.hue)),
                Part::Hues => ground.child(hues()),
            })
            .child(match part {
                Part::Shades => {
                    knob(color.saturation, (1. - color.value) / (1. - DARKEST), color.rgb())
                }
                Part::Hues => {
                    let pure = Hsv { saturation: 1., value: 1., ..color };
                    knob(color.hue / 360., 0.5, pure.rgb())
                }
            })
            .child(crate::widgets::hint::anchor(picker.bounds[part as usize].clone()))
            .track_focus(&picker.focus[part as usize])
            .tab_index(0)
            .when(self.keyboard_navigation, |d| {
                d.focus(move |d| {
                    d.shadow(vec![BoxShadow {
                        color: accent.into(),
                        offset: Point::default(),
                        blur_radius: px(0.),
                        spread_radius: px(2.),
                    }])
                })
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, event: &MouseDownEvent, _, cx| {
                    s.interface_runtime.picker.dragging = Some(part);
                    s.drag_color(event.position, cx);
                }),
            )
            .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, cx| {
                if s.color_key(part, &event.keystroke.key, cx) {
                    cx.stop_propagation();
                }
            }))
    }

    pub(super) fn color_picker(&self, scale: f32, cx: &mut Context<Self>) -> Div {
        let colors = palette(cx);
        let code = self.interface_runtime.picker.code.clone();
        div()
            .debug_selector(|| "interface-own-accent".into())
            .mt(px(16.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(self.color_area(Part::Shades, 132., cx))
            .child(self.color_area(Part::Hues, 14., cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .size(px(30.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(colors.line)
                            .bg(rgb(self.picked().rgb())),
                    )
                    .child(
                        div()
                            .w(px(104.))
                            .p(px(7.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(colors.line)
                            .bg(colors.card)
                            .child(code),
                    )
                    .child(
                        copy(cx, self.interface_text("drag_to_choose"), 12. * scale)
                            .flex_1()
                            .min_w_0(),
                    ),
            )
    }
}
