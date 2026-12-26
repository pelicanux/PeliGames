//! SelectionMenu's compact list, from theme/selectionMenus.css.
//! Triggers retain the style of their owning surface.
use super::palette;
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};

/// Computed geometry placing a dropdown inside the viewport while staying anchored.
#[derive(Clone, Copy, Debug)]
pub struct BoundedDropdownLayout {
    pub left: f32,
    pub width: f32,
    pub max_height: f32,
    pub opens_below: bool,
    pub top: f32,
    pub bottom: f32,
}

/// Computes bounded viewport placement (prefers opening below unless cramped).
pub fn bounded_dropdown_layout(
    anchor: Bounds<Pixels>,
    window_size: Size<Pixels>,
    preferred_max: f32,
    min_width: f32,
) -> BoundedDropdownLayout {
    let ww = f32::from(window_size.width);
    let wh = f32::from(window_size.height);
    let margin = 8.0_f32;
    let top_limit = 56.0_f32;
    let gap = 8.0_f32;
    let below = (wh - f32::from(anchor.bottom()) - gap - margin).max(0.);
    let above = (f32::from(anchor.top()) - gap - top_limit).max(0.);
    let opens_below = below >= preferred_max || below >= above;
    let max_height = preferred_max
        .min(if opens_below { below } else { above })
        .max(48.);
    let width = f32::from(anchor.size.width)
        .max(min_width)
        .min((ww - margin * 2.).max(48.));
    let left = f32::from(anchor.left()).clamp(margin, (ww - width - margin).max(margin));
    BoundedDropdownLayout {
        left,
        width,
        max_height,
        opens_below,
        top: f32::from(anchor.bottom()) + gap,
        bottom: wh - (f32::from(anchor.top()) - gap),
    }
}

/// Invisible full-bleed child that records the parent button's layout bounds.
pub fn anchor_tracker(cell: Rc<Cell<Bounds<Pixels>>>) -> AnyElement {
    canvas(
        move |bounds, _, _| {
            cell.set(bounds);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

pub fn compact_surface(cx: &App, id: SharedString, width: f32) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .w(px(width))
        .p(px(5.))
        .rounded(px(14.))
        .border_1()
        .border_color(rgba(0x96a0b433))
        .bg(rgb(if palette(cx).light {
            0xf8f9fc
        } else {
            0x1b1e27
        }))
        .shadow(vec![BoxShadow {
            color: rgba(0x00000055).into(),
            offset: point(px(0.), px(12.)),
            blur_radius: px(32.),
            spread_radius: px(0.),
        }])
        .occlude()
        .overflow_hidden()
        .flex()
        .flex_col()
}
pub fn compact_option(
    control: Stateful<Div>,
    label: String,
    selected: bool,
    scale: f32,
    cx: &App,
) -> Stateful<Div> {
    let colors = palette(cx);
    control
        .w_full()
        .h_auto()
        .min_h(px(28.))
        .my(px(1.))
        .py(px(5.))
        .px(px(8.))
        .border_0()
        .rounded(px(8.))
        .gap(px(12.))
        .items_center()
        .justify_between()
        .font_weight(FontWeight::NORMAL)
        .text_size(px(12. * scale))
        .line_height(relative(1.4))
        .bg(if selected {
            Hsla::from(rgb(colors.accent)).opacity(0.14)
        } else {
            transparent_black()
        })
        .text_color(rgb(if selected {
            colors.accent
        } else if colors.light {
            0x242b3a
        } else {
            0xd9deea
        }))
        .hover(|d| {
            d.bg(rgba(0xa0aabe1a))
                .text_color(rgb(if colors.light { 0x242b3a } else { 0xffffff }))
        })
        .child(div().flex_1().min_w_0().whitespace_nowrap().child(label))
}
