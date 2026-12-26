//! Feedback on the media card while its action fetches the next view.
use super::*;
use std::{
    f32::consts::{FRAC_PI_2, TAU},
    time::Duration,
};

impl Panel {
    pub(super) fn media_loading_overlay(&self, action_id: &str, cx: &App) -> Div {
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let logo = crate::widgets::brand::logo(50.);
        let (orbit, logo) = if self.reduce_motion {
            (orbit(accent, 0.), logo.into_any_element())
        } else {
            let ring = div().absolute().inset_0().with_animation(
                SharedString::from(format!("native-media-orbit-{action_id}")),
                Animation::new(Duration::from_millis(1400)).repeat(),
                move |ring, phase| ring.child(orbit(accent, phase)),
            );
            let pulse = logo.with_animation(
                SharedString::from(format!("native-media-pulse-{action_id}")),
                Animation::new(Duration::from_millis(1800)).repeat(),
                |logo, phase| {
                    let pulse = 0.5 - 0.5 * (phase * TAU).cos();
                    logo.size(px(47. + 3. * pulse)).opacity(0.75 + 0.25 * pulse)
                },
            );
            (ring.into_any_element(), pulse.into_any_element())
        };
        div()
            .debug_selector(|| "native-media-loading".into())
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .bg(rgba(0x070b14a6))
            .text_color(rgb(0xe2e8f0))
            .text_size(px(13.))
            .child(
                div()
                    .relative()
                    .size(px(76.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(orbit)
                    .child(logo),
            )
            .child(self.label("Carregando…", "Loading…"))
    }
}

fn orbit(accent: Hsla, phase: f32) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let center = bounds.center();
            let radius = bounds.size.width / 2. - px(1.);
            let mut path = PathBuilder::stroke(px(2.));
            for step in 0..=32 {
                let angle = phase * TAU - FRAC_PI_2 + (step as f32 / 32.) * std::f32::consts::PI;
                let point = center + point(radius * angle.cos(), radius * angle.sin());
                if step == 0 {
                    path.move_to(point);
                } else {
                    path.line_to(point);
                }
            }
            let track = quad(
                bounds,
                px(38.),
                transparent_black(),
                px(2.),
                accent.opacity(0.14),
                BorderStyle::Solid,
            );
            window.paint_quad(track);
            if let Ok(arc) = path.build() {
                window.paint_path(arc, accent);
            }
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}
