//! Percentage sliders of the Interface page: dragging, keyboard and saving.
use super::*;
use peligames_desktop::interface::{Background, NeonWave, Preferences};
use std::{cell::Cell, ops::RangeInclusive, rc::Rc};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Slider {
    Glass,
    NeonIntensity,
    NeonReaction,
    Veil,
}

impl Slider {
    fn id(self) -> &'static str {
        match self {
            Self::Glass => "interface-blur",
            Self::NeonIntensity => "neon-wave-intensity",
            Self::NeonReaction => "neon-wave-reaction",
            Self::Veil => "interface-background-veil",
        }
    }
    fn range(self) -> RangeInclusive<u8> {
        match self {
            Self::Glass => 0..=100,
            Self::NeonIntensity => NeonWave::INTENSITY,
            Self::NeonReaction => NeonWave::REACTION,
            Self::Veil => Background::VEIL,
        }
    }
    fn value(self, preferences: &mut Preferences) -> &mut u8 {
        match self {
            Self::Glass => &mut preferences.windows,
            Self::NeonIntensity => &mut preferences.neon_wave.intensity,
            Self::NeonReaction => &mut preferences.neon_wave.reaction,
            Self::Veil => &mut preferences.background.veil,
        }
    }
    /// Track height and thumb size.
    fn size(self) -> (f32, f32) {
        match self {
            Self::Glass | Self::Veil => (14., 26.),
            Self::NeonIntensity | Self::NeonReaction => (6., 16.),
        }
    }
}

pub struct Sliders {
    bounds: [Rc<Cell<Bounds<Pixels>>>; 4],
    focus: [FocusHandle; 4],
    dragging: Option<Slider>,
}

impl Sliders {
    pub fn new(cx: &mut App) -> Self {
        Self {
            bounds: Default::default(),
            focus: std::array::from_fn(|_| cx.focus_handle()),
            dragging: None,
        }
    }
    #[cfg(all(test, feature = "ui-tests"))]
    pub fn glass_focus(&self) -> &FocusHandle {
        &self.focus[Slider::Glass as usize]
    }
}

impl Shell {
    pub(super) fn slider(
        &self,
        slider: Slider,
        value: u8,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (track, thumb) = slider.size();
        let range = slider.range();
        let share = value.saturating_sub(*range.start()) as f32
            / (range.end() - range.start()) as f32;
        let accent = rgb(palette(cx).accent);
        let sliders = &self.interface_runtime.sliders;
        div()
            .id(slider.id())
            .debug_selector(move || slider.id().into())
            .h(px(thumb + 2.))
            .flex()
            .items_center()
            .cursor_pointer()
            .child(
                div()
                    .relative()
                    .h(px(track))
                    .w_full()
                    .rounded_full()
                    .bg(rgba(0xffffff20))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .h_full()
                            .w(relative(share))
                            .rounded_l(px(track / 2.))
                            .bg(accent),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(relative(share))
                            .ml(px(-thumb / 2.))
                            .top(px((track - thumb) / 2.))
                            .size(px(thumb))
                            .rounded_full()
                            .map(|knob| match slider {
                                Slider::Glass | Slider::Veil => {
                                    knob.border_3().border_color(accent).bg(rgb(0xffffff))
                                }
                                _ => knob.bg(accent),
                            }),
                    ),
            )
            .child(crate::widgets::hint::anchor(
                sliders.bounds[slider as usize].clone(),
            ))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                    s.interface_runtime.sliders.dragging = Some(slider);
                    s.drag_interface_slider(e.position, cx);
                }),
            )
            .track_focus(&sliders.focus[slider as usize])
            .focusable()
            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
                let range = slider.range();
                let value = *slider.value(&mut s.preferences.interface);
                let next = match e.keystroke.key.as_str() {
                    "left" | "down" => value.saturating_sub(1),
                    "right" | "up" => value.saturating_add(1),
                    "home" => *range.start(),
                    "end" => *range.end(),
                    _ => return,
                };
                let next = next.clamp(*range.start(), *range.end());
                s.update_interface(|p| *slider.value(p) = next, cx);
                cx.stop_propagation();
            }))
    }

    pub fn drag_interface(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        self.drag_interface_slider(position, cx);
        self.drag_color(position, cx);
    }

    pub fn finish_interface_drag(&mut self, cx: &mut Context<Self>) {
        self.finish_interface_slider(cx);
        self.finish_color(cx);
    }

    /// Shows the value under the pointer; it is saved when the button is released.
    fn drag_interface_slider(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(slider) = self.interface_runtime.sliders.dragging else {
            return;
        };
        let bounds = self.interface_runtime.sliders.bounds[slider as usize].get();
        if bounds.size.width <= px(0.) {
            return;
        }
        let share = ((position.x - bounds.origin.x) / bounds.size.width).clamp(0., 1.);
        let range = slider.range();
        let length = (range.end() - range.start()) as f32;
        *slider.value(&mut self.preferences.interface) =
            range.start() + (share * length).round() as u8;
        self.apply_interface_palette(cx);
    }

    fn finish_interface_slider(&mut self, cx: &mut Context<Self>) {
        if self.interface_runtime.sliders.dragging.take().is_some() {
            // The dragged value is already in the preferences.
            self.update_interface(|_| (), cx);
        }
    }
}
