//! The palette with every color: the shades of one hue, the hues under them and the code.
use super::*;
use crate::widgets::input::TextInput;
use peligames_desktop::{
    color::{self, Hsv, Limits},
    interface::{Appearance, Preferences},
};
use std::{cell::Cell, rc::Rc};

const KNOB: f32 = 16.;

/// What a color is being chosen for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Accent,
    Background,
}

impl Target {
    pub const ALL: [Self; 2] = [Self::Accent, Self::Background];

    fn id(self) -> &'static str {
        match self {
            Self::Accent => "interface-own-accent",
            Self::Background => "interface-own-background",
        }
    }
    fn color(self, preferences: &mut Preferences) -> &mut u32 {
        match self {
            Self::Accent => &mut preferences.own_accent.color,
            Self::Background => &mut preferences.background.color,
        }
    }
    fn limits(self, appearance: Appearance) -> Limits {
        match self {
            Self::Accent => Limits::ACCENT,
            Self::Background => Limits::background(appearance),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Shades,
    Hues,
}

struct Picker {
    bounds: [Rc<Cell<Bounds<Pixels>>>; 2],
    focus: [FocusHandle; 2],
    code: Entity<TextInput>,
    /// What was chosen, as a gray does not say its hue.
    chosen: Option<Hsv>,
}

pub struct Pickers {
    of: [Picker; 2],
    dragging: Option<(Target, Part)>,
}

impl Pickers {
    pub fn new(cx: &mut App) -> Self {
        let picker = |cx: &mut App| Picker {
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
        };
        Self { of: std::array::from_fn(|_| picker(cx)), dragging: None }
    }
}

/// From the left, a color with no saturation to the whole one, and darker towards the bottom.
fn shades(hue: f32, limits: &Limits) -> [Div; 2] {
    let whole = Hsv { hue, saturation: limits.saturation, value: 1. }.rgb();
    let layer = |angle, from: Hsla, to: Hsla| {
        let stops = (linear_color_stop(from, 0.), linear_color_stop(to, 1.));
        div().absolute().inset_0().bg(linear_gradient(angle, stops.0, stops.1))
    };
    let dark = |value: f32| black().opacity(1. - value);
    [
        layer(90., white(), rgb(whole).into()),
        layer(180., dark(*limits.value.end()), dark(*limits.value.start())),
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
    fn picker_limits(&self, target: Target) -> Limits {
        target.limits(self.preferences.interface.appearance)
    }

    fn picked(&self, target: Target) -> Hsv {
        let mut preferences = self.preferences.interface.clone();
        let color = *target.color(&mut preferences);
        let kept = self.interface_runtime.pickers.of[target as usize].chosen;
        let chosen = kept.filter(|chosen| chosen.rgb() == color).unwrap_or_else(|| Hsv::of(color));
        chosen.within(&self.picker_limits(target))
    }

    /// Shows a color at once. It is saved apart, for a drag to be saved only at its end.
    fn pick(&mut self, target: Target, color: Hsv, cx: &mut Context<Self>) {
        self.interface_runtime.pickers.of[target as usize].chosen = Some(color);
        *target.color(&mut self.preferences.interface) = color.rgb();
        self.write_color_code(target, cx);
        self.apply_interface_palette(cx);
    }

    /// Puts the code of the color in its field.
    pub(super) fn write_color_code(&mut self, target: Target, cx: &mut Context<Self>) {
        let color = *target.color(&mut self.preferences.interface);
        let code = self.interface_runtime.pickers.of[target as usize].code.clone();
        if color::parse(&code.read(cx).content) != Some(color) {
            code.update(cx, |input, cx| input.set_content(format!("#{color:06X}"), cx));
        }
    }

    /// Follows what is written in the fields of the codes.
    pub(crate) fn watch_color_codes(&mut self, cx: &mut Context<Self>) {
        for target in Target::ALL {
            self.write_color_code(target, cx);
            let code = &self.interface_runtime.pickers.of[target as usize].code;
            let watch = cx.observe(code, move |s, code, cx| {
                let Some(color) = color::parse(&code.read(cx).content) else {
                    return;
                };
                if color != *target.color(&mut s.preferences.interface) {
                    s.interface_runtime.pickers.of[target as usize].chosen = None;
                    s.update_interface(|p| *target.color(p) = color, cx);
                }
            });
            self._subscriptions.push(watch);
        }
    }

    pub(super) fn drag_color(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some((target, part)) = self.interface_runtime.pickers.dragging else {
            return;
        };
        let bounds = self.interface_runtime.pickers.of[target as usize].bounds[part as usize].get();
        if bounds.is_empty() {
            return;
        }
        let at = position - bounds.origin;
        let share = |at: Pixels, whole: Pixels| (at / whole).clamp(0., 1.);
        let (x, y) = (share(at.x, bounds.size.width), share(at.y, bounds.size.height));
        let limits = self.picker_limits(target);
        let mut color = self.picked(target);
        match part {
            Part::Hues => color.hue = x * 359.9,
            Part::Shades => {
                let (low, high) = limits.value.clone().into_inner();
                color.saturation = x * limits.saturation;
                color.value = high - y * (high - low);
            }
        }
        self.pick(target, color, cx);
    }

    pub(super) fn finish_color(&mut self, cx: &mut Context<Self>) {
        if self.interface_runtime.pickers.dragging.take().is_some() {
            // The chosen color is already in the preferences.
            self.update_interface(|_| (), cx);
        }
    }

    fn color_key(&mut self, target: Target, part: Part, key: &str, cx: &mut Context<Self>) -> bool {
        let (x, y) = match key {
            "left" => (-1., 0.),
            "right" => (1., 0.),
            "up" => (0., 1.),
            "down" => (0., -1.),
            _ => return false,
        };
        let limits = self.picker_limits(target);
        let mut color = self.picked(target);
        match part {
            Part::Hues => color.hue = (color.hue + 4. * (x + y)).rem_euclid(360.),
            Part::Shades => {
                let (low, high) = limits.value.clone().into_inner();
                color.saturation = (color.saturation + 0.03 * limits.saturation * x).max(0.);
                color.value += 0.03 * (high - low) * y;
            }
        }
        self.pick(target, color.within(&limits), cx);
        self.update_interface(|_| (), cx);
        true
    }

    fn color_area(
        &self,
        target: Target,
        part: Part,
        height: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let picker = &self.interface_runtime.pickers.of[target as usize];
        let (limits, color) = (self.picker_limits(target), self.picked(target));
        let (low, high) = limits.value.clone().into_inner();
        let name = match part {
            Part::Shades => "shades",
            Part::Hues => "hues",
        };
        let id = format!("{}-{name}", target.id());
        let selector = id.clone();
        let accent = rgb(palette(cx).accent);
        let radius = px(if part == Part::Hues { height / 2. } else { 10. });
        let ground = div().absolute().inset_0().rounded(radius).clip_corners();
        div()
            .id(SharedString::from(id))
            .debug_selector(move || selector)
            .relative()
            .h(px(height))
            .rounded(radius)
            .cursor_pointer()
            .child(match part {
                Part::Shades => ground.children(shades(color.hue, &limits)),
                Part::Hues => ground.child(hues()),
            })
            .child(match part {
                Part::Shades => knob(
                    color.saturation / limits.saturation,
                    (high - color.value) / (high - low),
                    color.rgb(),
                ),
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
                    s.interface_runtime.pickers.dragging = Some((target, part));
                    s.drag_color(event.position, cx);
                }),
            )
            .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, cx| {
                if s.color_key(target, part, &event.keystroke.key, cx) {
                    cx.stop_propagation();
                }
            }))
    }

    pub(super) fn color_picker(&self, target: Target, scale: f32, cx: &mut Context<Self>) -> Div {
        let colors = palette(cx);
        let code = self.interface_runtime.pickers.of[target as usize].code.clone();
        // Side by side when there is room, and one over the other when there is not.
        let column = || div().flex_1().min_w(px(320.)).flex().flex_col().gap(px(14.));
        div()
            .debug_selector(move || target.id().into())
            .mt(px(16.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(28.))
            .gap_y(px(14.))
            .child(column().child(self.color_area(target, Part::Shades, 132., cx)))
            .child(
                column().child(self.color_area(target, Part::Hues, 14., cx)).child(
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
                                .bg(rgb(self.picked(target).rgb())),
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
                ),
            )
    }
}
