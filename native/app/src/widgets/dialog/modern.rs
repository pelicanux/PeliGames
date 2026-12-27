//! The plain surface of the welcome tour and of the AppImage question: `.welcome-tour-modern` in
//! WelcomeModal.css. Every size is the one of the stylesheet, before the interface scale.
use crate::widgets::{icons::icon, palette};
use gpui::{prelude::*, *};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
};

#[derive(Clone, Copy)]
pub(crate) struct Look {
    pub surface: Rgba,
    pub card: Rgba,
    pub line: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub accent: Hsla,
    pub accent_light: Hsla,
    pub light: bool,
    pub scale: f32,
    /// Where the overlay starts, below the bar that moves and closes the window.
    top: Pixels,
}

impl Look {
    pub fn of(top: Pixels, cx: &App) -> Self {
        let colors = palette(cx);
        let light = colors.light;
        let of = |on_light, on_dark| if light { on_light } else { on_dark };
        Self {
            surface: rgba(of(0xf7f8fcf7, 0x14151df7)),
            card: rgba(of(0x1418280b, 0xffffff0e)),
            line: rgba(of(0x1418281a, 0xffffff17)),
            text: rgb(of(0x141724, 0xf2f3f8)),
            muted: rgb(of(0x5d6378, 0xa0a5b8)),
            accent: rgb(colors.accent).into(),
            accent_light: rgb(colors.tones.soft).into(),
            light,
            scale: colors.text_scale,
            top,
        }
    }

    pub fn px(self, size: f32) -> Pixels {
        px(size * self.scale)
    }

    pub fn text(self, size: f32, line_height: f32) -> Div {
        div()
            .text_size(self.px(size))
            .line_height(self.px(size * line_height))
    }

    /// Dims the window below `top`.
    pub fn overlay(self, id: &'static str, dialog: Stateful<Div>, cx: &App) -> Stateful<Div> {
        div()
            .id(id)
            .absolute()
            .top(self.top)
            .bottom_0()
            .left_0()
            .right_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(if self.light { 0x18223261 } else { 0x00000099 }))
            .backdrop_blur(super::backdrop_blur(cx))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(dialog)
    }

    /// The tallest a dialog may be without touching the edges of the overlay.
    fn max_height(self, window: &Window) -> Pixels {
        window.viewport_size().height - self.top - px(32.)
    }

    pub fn dialog(self, id: &'static str, width: Pixels, window: &Window) -> Stateful<Div> {
        div()
            .id(id)
            .debug_selector(move || id.into())
            .relative()
            .w(width)
            .max_h(self.max_height(window))
            .flex()
            .flex_col()
            .rounded(px(24.))
            .clip_corners()
            .border_1()
            .border_color(self.line)
            .bg(self.surface)
            .shadow(vec![BoxShadow {
                color: rgba(0x00000055).into(),
                offset: point(px(0.), px(24.)),
                blur_radius: px(80.),
                spread_radius: px(0.),
            }])
            .text_color(self.text)
    }

    pub fn header(self) -> Div {
        div()
            .flex_shrink_0()
            .min_h(px(64.))
            .px(px(24.))
            .py(px(14.))
            .flex()
            .items_center()
            .gap(px(12.))
            .border_b_1()
            .border_color(self.line)
    }

    pub fn footer(self) -> Div {
        div()
            .flex_shrink_0()
            .px(px(24.))
            .py(px(14.))
            .flex()
            .items_center()
            .gap(px(12.))
            .border_t_1()
            .border_color(self.line)
    }

    pub fn button(self, id: &'static str, primary: bool) -> Stateful<Div> {
        let (fill, border) = if primary {
            (self.accent.opacity(0.18), self.accent.opacity(0.35))
        } else {
            (self.card.into(), self.line.into())
        };
        div()
            .id(id)
            .min_h(px(36.))
            .px(px(14.))
            .py(px(8.))
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .rounded(px(11.))
            .border_1()
            .border_color(border)
            .bg(fill)
            .text_size(self.px(12.))
            .line_height(self.px(18.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(self.text)
    }

    pub fn button_hover(self) -> impl Fn(StyleRefinement) -> StyleRefinement {
        move |style| style.bg(self.accent.opacity(0.25))
    }

    /// A label with an outline, after the title of a dialog.
    pub fn badge(self, label: String) -> Div {
        self.text(12.48, 1.4)
            .px(px(9.))
            .py(px(5.))
            .rounded_full()
            .border_1()
            .border_color(self.line)
            .text_color(self.muted)
            .child(label)
    }

    /// Closes the dialog, from the end of its header.
    pub fn close_button(self, id: &'static str, cx: &App) -> Stateful<Div> {
        div()
            .id(id)
            .size(px(30.))
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .rounded_full()
            .hover(self.button_hover())
            .child(icon(cx, "close").size(px(14.)))
    }

    /// The way out that does not compete with the buttons of the footer.
    pub fn quiet_button(self, id: &'static str, enabled: bool, label: String) -> Stateful<Div> {
        self.text(12., 1.5)
            .id(id)
            .px(px(8.))
            .py(px(6.))
            .rounded(px(7.))
            .border_1()
            .border_color(transparent_black())
            .text_color(self.muted)
            .when(enabled, |d| {
                d.hover(move |d| {
                    d.bg(self.accent.opacity(0.12))
                        .border_color(self.accent.opacity(0.3))
                        .text_color(self.accent_light)
                })
            })
            .child(label)
    }

    pub fn error(self, message: String) -> Div {
        self.text(12., 1.5)
            .mt(px(12.))
            .text_color(rgb(if self.light { 0xb42318 } else { 0xf87171 }))
            .child(message)
    }
}

/// The controls of one dialog in the order they are shown. The Tab key stays among them.
#[derive(Default)]
pub(crate) struct Controls {
    handles: RefCell<BTreeMap<SharedString, FocusHandle>>,
    order: RefCell<Vec<SharedString>>,
    /// Whether the focus is being moved by the keyboard, which is when it is worth showing.
    keyboard: Cell<bool>,
}

impl Controls {
    /// Called before each frame adds its controls.
    pub fn begin(&self) {
        self.order.borrow_mut().clear();
    }

    fn handle(&self, id: &SharedString, cx: &App) -> FocusHandle {
        self.handles
            .borrow_mut()
            .entry(id.clone())
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }

    /// Makes `element` a control that a click, Enter or Space activates. `radius` is its own.
    pub fn add<S: 'static>(
        &self,
        id: impl Into<SharedString>,
        element: Stateful<Div>,
        radius: f32,
        enabled: bool,
        window: &Window,
        cx: &Context<S>,
        activate: impl Fn(&mut S, &mut Window, &mut Context<S>) + 'static,
    ) -> Stateful<Div> {
        let id = id.into();
        let element = element.debug_selector({
            let id = id.clone();
            move || id.to_string()
        });
        if !enabled {
            return element.opacity(0.5).cursor_default();
        }
        let handle = self.handle(&id, cx);
        self.order.borrow_mut().push(id);
        let shown = self.keyboard.get() && handle.is_focused(window);
        element
            .relative()
            .track_focus(&handle)
            .cursor_pointer()
            .when(shown, |d| {
                d.child(
                    div()
                        .absolute()
                        .inset(px(-6.))
                        .rounded(px(radius + 6.))
                        .border_2()
                        .border_color(rgb(palette(cx).accent)),
                )
            })
            .on_click(cx.listener(move |state, _, window, cx| activate(state, window, cx)))
    }

    /// Moves the focus to the next control, or to the previous one, going around at the ends.
    pub fn cycle(&self, backwards: bool, window: &mut Window, cx: &App) {
        self.keyboard.set(true);
        let order = self.order.borrow();
        if order.is_empty() {
            return;
        }
        let current = order
            .iter()
            .position(|id| self.handle(id, cx).is_focused(window));
        let next = match (current, backwards) {
            (None | Some(0), true) => order.len() - 1,
            (None, false) => 0,
            (Some(index), true) => index - 1,
            (Some(index), false) => (index + 1) % order.len(),
        };
        self.handle(&order[next], cx).focus(window);
    }

    pub fn hide_focus(&self) {
        self.keyboard.set(false);
    }
}
