//! The top of the screen: the name that opens the menu, the clock and, over a screen of the
//! window, the way back. In the library the name is also reached by the directions.
use super::{
    Event, FullScreen, hints,
    metrics::{BODY, HEADER, MARGIN, Metrics, SMALL},
    now,
    parts::RADIUS,
};
use crate::{
    screens::titlebar,
    widgets::{
        clock::time_of_day,
        focus_nav::{Target, ring},
        icons::icon_colored,
        palette, typography,
    },
};
use gpui::{prelude::*, *};

pub(super) const BRAND: &str = "full-screen-brand";

pub(super) const ARRANGE: &str = "full-screen-arrange";
pub(super) const APPEARANCE: &str = "full-screen-appearance";
pub(super) const GROUP: &str = "header";

/// What the titles leave to the name on their left and to what is on their right.
pub(super) fn brand_width(metrics: &Metrics) -> f32 {
    metrics.of(HEADER * 2.5)
}

pub(super) fn end_width(metrics: &Metrics) -> f32 {
    metrics.of(MARGIN + 340.)
}

/// The buttons after the titles.
pub(super) fn end_targets(metrics: &Metrics) -> [Target; 2] {
    let (width, start) = (metrics.of(140.), metrics.width - end_width(metrics));
    [(ARRANGE, 0.), (APPEARANCE, 1.)].map(|(id, index)| Target {
        id: id.into(),
        group: GROUP,
        area: Bounds::new(
            point(px(start + index * width), -metrics.px(HEADER)),
            size(px(width), metrics.px(HEADER / 2.)),
        ),
    })
}

/// The name as something the focus goes to, over the first row of the library.
pub(super) fn target(metrics: &Metrics) -> Target {
    Target {
        id: BRAND.into(),
        group: GROUP,
        area: Bounds::new(
            point(metrics.px(MARGIN), -metrics.px(HEADER)),
            size(metrics.px(HEADER * 2.), metrics.px(HEADER / 2.)),
        ),
    }
}

impl FullScreen {
    pub(super) fn header(&self, metrics: &Metrics, cx: &mut Context<Self>) -> Div {
        div()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(metrics.px(HEADER))
            .pl(metrics.px(MARGIN - 12.))
            .pr(metrics.px(MARGIN))
            .flex()
            .items_center()
            .gap(metrics.px(16.))
            .child(match self.menu {
                // It is drawn over the menu, and here only its place is kept.
                Some(_) => brand_box(metrics).child(brand_face(34., metrics, cx)).invisible(),
                None => div().child(self.brand(34., metrics, cx)),
            })
            .child(self.title_row(metrics, cx))
            .children(
                self.game
                    .is_none()
                    .then(|| {
                        [
                            (ARRANGE, "toolbar-list", "arrange"),
                            (APPEARANCE, "interface-image", "appearance"),
                        ]
                        .map(|(id, icon, label)| self.end_button(id, icon, label, metrics, cx))
                    })
                    .into_iter()
                    .flatten(),
            )
            .children(self.call_mark(metrics, cx))
            .child(clock(metrics, cx))
    }

    pub(super) fn brand_over_menu(&self, metrics: &Metrics, cx: &mut Context<Self>) -> Option<Div> {
        self.menu.as_ref()?;
        Some(
            div()
                .absolute()
                .top_0()
                .left(metrics.px(MARGIN - 12.))
                .h(metrics.px(HEADER))
                .flex()
                .items_center()
                .child(self.brand(34., metrics, cx)),
        )
    }

    fn end_button(
        &self,
        id: &'static str,
        icon: &str,
        label: &str,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let focused = !self.covered() && self.library.nav.is(id);
        div()
            .id(id)
            .debug_selector(move || id.into())
            .relative()
            .flex_shrink_0()
            .px(metrics.px(12.))
            .py(metrics.px(6.))
            .flex()
            .items_center()
            .gap(metrics.px(8.))
            .rounded(metrics.px(RADIUS / 2.))
            .cursor_pointer()
            .text_size(metrics.px(SMALL + 1.))
            .text_color(rgb(colors.muted))
            .hover(|d| d.bg(accent.opacity(0.14)))
            .child(icon_colored(icon, rgb(colors.muted)).size(metrics.px(18.)))
            .child(self.text(label, cx))
            .when(focused, |d| {
                let ring = ring(metrics.of(RADIUS / 2.), metrics.scale, cx);
                d.child(ring.debug_selector(|| "full-screen-ring".into()))
            })
            .on_click(cx.listener(move |s, _, _, cx| s.press(&id.into(), cx)))
    }

    /// The name of the launcher, which opens and closes the menu.
    fn brand(&self, size: f32, metrics: &Metrics, cx: &mut Context<Self>) -> Stateful<Div> {
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let open = self.menu.is_some();
        let focused =
            !self.covered() && !self.visiting && self.game.is_none() && self.library.nav.is(BRAND);
        brand_box(metrics)
            .id(BRAND)
            .debug_selector(|| BRAND.into())
            .relative()
            .rounded(metrics.px(RADIUS))
            .cursor_pointer()
            .hover(|d| d.bg(accent.opacity(0.14)))
            .active(|d| d.bg(accent.opacity(0.26)))
            .when(open, |d| d.bg(accent.opacity(0.14)))
            .when(focused, |d| {
                let ring = ring(metrics.of(RADIUS), metrics.scale, cx);
                d.child(ring.debug_selector(|| "full-screen-ring".into()))
            })
            .child(brand_face(size, metrics, cx))
            .on_click(cx.listener(|s, _, _, cx| {
                s.toggle_menu(cx);
                cx.notify();
            }))
    }

    /// Takes the place of the title bar over a screen of the window, with its height.
    pub(super) fn visit_bar(&self, screen: &Metrics, cx: &mut Context<Self>) -> Stateful<Div> {
        // The height is fixed; only a small window makes the texts smaller.
        let metrics = &Metrics { scale: screen.scale.min(1.), ..*screen };
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let back = if self.game.is_some() { "to_game" } else { "to_library" };
        let hints: &[_] = if self.menu.is_some() {
            hints::MENU
        } else if self.pad.pointer.is_shown() {
            hints::POINTER
        } else if self.mouse_only {
            &[("key_escape", "back"), ("key_f10", "menu")]
        } else {
            &[
                ("key_arrows", "move"),
                ("key_enter", "choose"),
                ("key_escape", "back"),
                ("key_f10", "menu"),
            ]
        };
        let mouse_only = (self.mouse_only && self.menu.is_none()).then(|| {
            div()
                .debug_selector(|| "full-screen-mouse-only".into())
                .flex_shrink_0()
                .text_size(metrics.px(BODY - 1.))
                .text_color(rgb(colors.text))
                .child(self.text("mouse_only", cx))
        });
        div()
            .id("full-screen-visit-bar")
            .debug_selector(|| "full-screen-visit-bar".into())
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(px(titlebar::HEIGHT))
            .px(metrics.px(16.))
            .flex()
            .items_center()
            .gap(metrics.px(16.))
            .border_b_1()
            .border_color(colors.line)
            .bg(rgb(colors.background))
            .child(self.brand(24., metrics, cx))
            .child(
                div()
                    .id("full-screen-return")
                    .debug_selector(|| "full-screen-return".into())
                    .h(px(titlebar::HEIGHT - 12.))
                    .px(metrics.px(14.))
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(metrics.px(8.))
                    .rounded(metrics.px(RADIUS / 2.))
                    .border_1()
                    .border_color(rgb(colors.border))
                    .bg(rgb(colors.surface))
                    .cursor_pointer()
                    .hover(|d| d.border_color(accent))
                    .active(|d| d.bg(accent.opacity(0.2)))
                    .text_size(metrics.px(BODY - 1.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(icon_colored("installer-back", rgb(colors.text)).size(metrics.px(18.)))
                    .child(self.text(back, cx))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::Return))),
            )
            .child(div().flex_1())
            .children(mouse_only)
            .child(self.hint_row(hints, metrics, cx).gap(metrics.px(18.)))
            .children(self.call_mark(metrics, cx))
            .child(clock(metrics, cx))
    }
}

/// Three lines: the drawing that says there is a menu behind the name.
fn menu_mark(size: f32, metrics: &Metrics, ink: Rgba) -> Div {
    let line = || div().w_full().h(metrics.px(2.5)).rounded_full().bg(ink);
    div().size(metrics.px(size)).flex_shrink_0().flex().flex_col().justify_around().children([
        line(),
        line(),
        line(),
    ])
}

fn clock(metrics: &Metrics, cx: &App) -> Div {
    div()
        .flex_shrink_0()
        .text_size(metrics.px(SMALL + 4.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette(cx).muted))
        .child(time_of_day(now().as_millis() as i64))
}

fn brand_box(metrics: &Metrics) -> Div {
    div().px(metrics.px(12.))
}

fn brand_face(size: f32, metrics: &Metrics, cx: &App) -> Div {
    let colors = palette(cx);
    div()
        .flex()
        .items_center()
        .gap(metrics.px(size * 0.3))
        .child(menu_mark(size * 0.62, metrics, rgb(colors.muted)))
        .child(
            div()
                .flex()
                .font_family(typography::RETRO)
                .text_size(metrics.px(size))
                .child("Peli")
                .child(div().text_color(rgb(colors.accent)).child("Games")),
        )
}
