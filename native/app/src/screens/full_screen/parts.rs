//! Controls shared by the screens of the mode.
use super::{FullScreen, metrics::Metrics};
use crate::widgets::{focus_nav::ring, icons::icon_colored, palette};
use gpui::{prelude::*, *};

pub(super) const RADIUS: f32 = 16.;

pub(super) struct Button {
    pub id: &'static str,
    pub label: String,
    pub icon: Option<&'static str>,
    pub area: Bounds<Pixels>,
    pub focused: bool,
}

impl FullScreen {
    /// Places `element` at `area` and gives it what every target answers to: the ring, the mouse
    /// over it and the click. `radius` is the one of the element.
    pub(super) fn target(
        &self,
        id: SharedString,
        area: Bounds<Pixels>,
        focused: bool,
        radius: f32,
        element: impl IntoElement,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.target_with_room(id, area, focused, (radius, 0.), element, metrics, cx)
    }

    /// The same, with the ring farther from an element that is drawn bigger than its `area`.
    pub(super) fn target_with_room(
        &self,
        id: SharedString,
        area: Bounds<Pixels>,
        focused: bool,
        (radius, room): (f32, f32),
        element: impl IntoElement,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (pointed, pressed, selector) = (id.clone(), id.clone(), id.to_string());
        div()
            .id(id)
            .debug_selector(move || selector)
            .absolute()
            .left(area.left())
            .top(area.top())
            .w(area.size.width)
            .h(area.size.height)
            .cursor_pointer()
            .active(|d| d.opacity(0.75))
            .child(element)
            .when(focused, |d| {
                let ring = ring(metrics.of(radius + room), metrics.scale, cx)
                    .debug_selector(|| "full-screen-ring".into());
                d.child(div().absolute().inset(-metrics.px(room)).child(ring))
            })
            .on_mouse_move(cx.listener(move |s, _, _, cx| s.point(&pointed, cx)))
            .on_click(cx.listener(move |s, _, _, cx| s.press(&pressed, cx)))
    }

    pub(super) fn button(
        &self,
        button: Button,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let colors = palette(cx);
        let ink = rgb(colors.text);
        let face = div()
            .size_full()
            .px(metrics.px(20.))
            .flex()
            .items_center()
            .justify_center()
            .gap(metrics.px(12.))
            .rounded(metrics.px(RADIUS))
            .border_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.surface))
            .font_weight(FontWeight::SEMIBOLD)
            .children(button.icon.map(|name| icon_colored(name, ink).size(metrics.px(22.))))
            .child(div().min_w_0().truncate().child(button.label));
        self.target(button.id.into(), button.area, button.focused, RADIUS, face, metrics, cx)
    }
}
