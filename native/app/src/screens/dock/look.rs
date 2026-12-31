//! How the dock looks: the menu of an old game, with an arrow at the page that is open.
use crate::{
    state::Shell,
    widgets::{
        category_rail::{mix_hsla, render_underline},
        palette,
        typography::RETRO,
    },
};
use gpui::{prelude::*, *};

/// The color of an item, and how much of it is shown as pointed and as open, from 0 to 1.
pub(in crate::screens) struct Highlight {
    pub ink: Hsla,
    hover: f32,
    pub selected: f32,
}

impl Highlight {
    /// The line of light under an item, which grows under the mouse and stays at the open page.
    pub(in crate::screens) fn underline(&self, id: &str, cx: &App) -> Div {
        let id = format!("dock-line-{id}");
        div()
            .absolute()
            .bottom_0()
            .left(px(5.))
            .right(px(5.))
            .child(render_underline(id, palette(cx), true, self.hover, self.selected))
    }
}

impl Shell {
    pub(in crate::screens) fn dock_highlight(
        &self,
        id: &str,
        hovered: bool,
        selected: bool,
        cx: &App,
    ) -> Highlight {
        let colors = palette(cx);
        let mut motion = self.nav_motion.borrow_mut();
        let mut sample = |name: &str, on, seconds| {
            let still = self.preferences.reduce_motion;
            motion.sample_color(
                &format!("dock-{name}:{id}"),
                on,
                self.motion_time(),
                still,
                seconds,
            )
        };
        let hover = sample("hover", hovered, 0.12);
        let selected = sample("selected", selected, 0.16);
        let quiet =
            mix_hsla(rgb(colors.muted).into(), rgb(colors.text).into(), 0.35 + 0.65 * hover);
        Highlight { ink: mix_hsla(quiet, rgb(colors.accent).into(), selected), hover, selected }
    }
}

/// The name of an item.
pub(in crate::screens) fn title(text: impl Into<SharedString>, size: Pixels) -> Div {
    div()
        .font_family(RETRO)
        .font_weight(FontWeight::NORMAL)
        .text_size(size)
        .line_height(relative(1.1))
        .truncate()
        .child(text.into())
}

/// Rounds to the pixels of the screen, for the points to have no blur between them.
fn snapped(corner: Point<Pixels>, window: &Window) -> Point<Pixels> {
    let scale = window.scale_factor();
    corner.map(|value| px((f32::from(value) * scale).round() / scale))
}

/// The arrow, in points of `side`. It arrives as `shown` goes from 0 to 1.
pub(in crate::screens) fn arrow(
    down: bool,
    side: f32,
    shown: f32,
    color: Hsla,
) -> impl IntoElement + Styled {
    let (width, height) = if down { (6., 3.) } else { (3., 6.) };
    let away = px((shown - 1.) * side * 2.);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            if shown < 0.01 {
                return;
            }
            let away = if down { point(px(0.), away) } else { point(away, px(0.)) };
            let corner = snapped(bounds.origin + away, window);
            for step in 0..3 {
                let step = step as f32;
                let (at, extent) = if down {
                    (point(step, step), size(6. - 2. * step, 1.))
                } else {
                    (point(step, step), size(1., 6. - 2. * step))
                };
                let place =
                    Bounds::new(corner + at.map(|v| px(v * side)), extent.map(|v| px(v * side)));
                window.paint_quad(fill(place, color.opacity(shown)));
            }
        },
    )
    .absolute()
    .w(px(width * side))
    .h(px(height * side))
}
