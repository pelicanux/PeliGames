//! Left-to-right reveal of a newly chosen theme over a still image of the previous one.
//! Timing and notice from `ThemeProvider.tsx` and `.theme-transition-status` in hackerman.css.
use super::ThemeEffects;
use crate::widgets::{palette, typography};
use gpui::{prelude::*, *};
use peligames_desktop::interface::InterfaceTheme;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

pub(super) const DURATION: Duration = Duration::from_millis(1800);

pub(super) struct Reveal {
    previous: Arc<RenderImage>,
    started: Instant,
}

impl ThemeEffects {
    /// The previous theme stays on screen and gives way to the interface drawn from now on.
    pub fn begin_reveal(&mut self, previous: Arc<RenderImage>, cx: &mut Context<Self>) {
        self.reveal = Some(Reveal {
            previous,
            started: Instant::now(),
        });
        cx.notify();
    }

    pub fn transitioning(&self) -> bool {
        self.reveal.is_some()
    }

    pub(super) fn finish_reveal(&mut self, window: &mut Window) {
        if let Some(reveal) = self
            .reveal
            .take_if(|reveal| reveal.started.elapsed() >= DURATION)
        {
            let _ = window.drop_image(reveal.previous);
        }
    }

    /// Covers the window, so nothing can be used before the new theme is in place.
    pub fn reveal_layer(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        let reveal = self.reveal.as_ref()?;
        window.request_animation_frame();
        let previous = reveal.previous.clone();
        let edge = edge(reveal.started.elapsed());
        Some(
            div()
                .id("theme-transition")
                .debug_selector(|| "theme-transition".into())
                .occlude()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            let mut hidden = bounds;
                            hidden.origin.x += bounds.size.width * edge;
                            hidden.size.width = bounds.size.width * (1. - edge);
                            window.with_content_mask(Some(ContentMask { bounds: hidden }), |window| {
                                let _ =
                                    window.paint_image(bounds, Corners::default(), previous, 0, false);
                            });
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
                .child(notice(cx))
                .into_any_element(),
        )
    }
}

/// Share of the window that already shows the new theme.
fn edge(elapsed: Duration) -> f32 {
    let progress = elapsed.as_secs_f32() / DURATION.as_secs_f32();
    crate::widgets::motion::cubic_bezier(0.4, 0., 0.2, 1., progress)
}

fn notice(cx: &App) -> impl IntoElement + use<> {
    let colors = palette(cx);
    let hackerman = colors.theme == InterfaceTheme::Hackerman;
    let pixel = colors.theme == InterfaceTheme::PixelValley;
    let (start, end) = if hackerman {
        (0x04100af5, 0x050c08f5)
    } else if pixel {
        (0x4b3120f5, 0x352216f5)
    } else if colors.theme == InterfaceTheme::Cartridge {
        (0x3a3647f5, 0x25222ef5)
    } else if colors.light {
        (0xdce4eef5, 0xc6d3e4f5)
    } else {
        (0x0c1120f5, 0x130d1bf5)
    };
    div()
        .debug_selector(|| "theme-transition-status".into())
        .relative()
        .px(px(20.))
        .py(px(14.))
        .rounded(px(7.))
        .border_1()
        .border_color(Hsla::from(rgb(colors.accent)).opacity(0.5))
        .bg(linear_gradient(
            125.,
            linear_color_stop(rgba(start), 0.),
            linear_color_stop(rgba(end), 1.),
        ))
        .text_color(rgb(colors.tones.soft))
        .font_weight(FontWeight::NORMAL)
        .map(|notice| {
            if hackerman {
                notice
                    .font_family(typography::RETRO)
                    .text_size(px(22.))
                    .line_height(px(26.4))
            } else {
                notice
                    .font_family(typography::BODY)
                    .text_size(px(17.))
                    .line_height(px(22.1))
            }
        })
        .child(if pixel {
            "PIXEL VALLEY / GOOD MORNING, FARMER!"
        } else if colors.theme == InterfaceTheme::Cartridge {
            "CARTRIDGE / PRESS START"
        } else if colors.theme == InterfaceTheme::SixteenBits {
            "16 BITS / PLAYER 1 READY"
        } else if hackerman {
            "HACKERMAN / SYSTEM THEME LOADING_"
        } else {
            "PELiGAMES / SYSTEM THEME LOADING_"
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn the_new_theme_enters_from_the_left_and_fills_the_window() {
        assert_eq!(edge(Duration::ZERO), 0.);
        assert!((edge(DURATION) - 1.).abs() < 0.01);
        assert!((edge(DURATION * 2) - 1.).abs() < 0.01);
        let steps: Vec<f32> = (0..=18).map(|i| edge(Duration::from_millis(i * 100))).collect();
        assert!(steps.windows(2).all(|pair| pair[0] <= pair[1]));
        // cubic-bezier(.4, 0, .2, 1) crosses the middle before half of the time.
        assert!(steps[9] > 0.7 && steps[4] < 0.25);
    }
}
