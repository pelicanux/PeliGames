//! The cover beside the form, as the loading screen of a game: it comes out of a grid of pixels,
//! breathes, and has the bar with the answers that are already there.
use super::{cover_paint as paint, stages::ANSWERS, *};
use crate::{screens::library::artwork, widgets::brand};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

const RADIUS: f32 = 14.;
/// The grid gives way to the picture.
const APPEARING: Duration = Duration::from_millis(1100);
/// A light crosses the picture and a part of the bar is filled.
const CHARGING: Duration = Duration::from_millis(900);
/// What never ends moves slowly enough for this.
const BREATH: Duration = Duration::from_millis(33);

pub(super) struct Cover {
    source: Option<String>,
    born: Instant,
    /// When the picture was first there to be drawn.
    appeared: Rc<Cell<Option<Instant>>>,
    answered: usize,
    charged: Option<Instant>,
    breath: Option<Task<()>>,
}

impl Default for Cover {
    fn default() -> Self {
        Self {
            source: None,
            born: Instant::now(),
            appeared: Default::default(),
            answered: 0,
            charged: None,
            breath: None,
        }
    }
}

fn progress(since: Option<Instant>, whole: Duration) -> f32 {
    since.map_or(1., |since| (since.elapsed().as_secs_f32() / whole.as_secs_f32()).min(1.))
}

impl Cover {
    fn follow(&mut self, source: Option<&String>, answered: usize) {
        if self.source.as_ref() != source {
            self.source = source.cloned();
            self.appeared = Default::default();
        }
        if self.answered != answered {
            self.charged = (answered > self.answered).then(Instant::now);
            self.answered = answered;
        }
    }

    fn is_moving(&self) -> bool {
        progress(self.appeared.get(), APPEARING) < 1. || progress(self.charged, CHARGING) < 1.
    }
}

impl Shell {
    pub(super) fn move_installation_cover(&mut self, window: &Window, cx: &mut Context<Self>) {
        let answered = self.installation_answers(cx);
        let still = self.preferences.reduce_motion;
        let cover = &mut self.installation_layout.cover;
        cover.follow(self.installation_artwork.cover.as_ref(), answered);
        if still {
            return;
        }
        if cover.is_moving() {
            window.request_animation_frame();
        } else if cover.breath.is_none() && window.is_window_active() {
            cover.breath = Some(cx.spawn(async move |shell, cx| {
                cx.background_executor().timer(BREATH).await;
                let _ = shell.update(cx, |shell, cx| {
                    shell.installation_layout.cover.breath = None;
                    cx.notify();
                });
            }));
        }
    }

    pub(super) fn installation_cover_view(&self, width: f32, height: f32, cx: &App) -> Div {
        let still = self.preferences.reduce_motion;
        let cover = &self.installation_layout.cover;
        let accent = Hsla::from(rgb(palette(cx).accent));
        let seconds = if still { 0. } else { cover.born.elapsed().as_secs_f32() };
        let source = self.installation_artwork.cover.as_deref();
        let source = artwork::Source::new(source, width, height, false);
        let has_picture = source.is_some();
        let appeared = cover.appeared.clone();
        let charge = if still { 1. } else { progress(cover.charged, CHARGING) };
        let answered = cover.answered;
        let busy = self.installation_busy;
        let corners = Corners::all(px(RADIUS));
        let scene = canvas(
            move |_, window, cx| {
                let picture = source.and_then(|source| source.load(window, cx))?.ok()?;
                if appeared.get().is_none() {
                    appeared.set(Some(Instant::now()));
                    if !still {
                        window.request_animation_frame();
                    }
                }
                Some((picture, if still { 1. } else { progress(appeared.get(), APPEARING) }))
            },
            move |bounds, picture, window, _| {
                let clip = CornerClip { bounds, corner_radii: corners, fade: Point::default() };
                window.with_corner_clip(Some(clip), |window| {
                    let shown = picture.as_ref().map_or(0., |(_, shown)| *shown);
                    if let Some((picture, _)) = picture {
                        let plane = paint::plane(bounds, seconds);
                        let _ =
                            window.paint_image_unsnapped(plane, bounds, corners, picture, 0, false);
                        paint::embers(bounds, seconds, shown, accent, window);
                    }
                    paint::grid(bounds, seconds, shown, accent, window);
                    if has_picture && charge < 1. {
                        paint::sweep(bounds, charge, window);
                    }
                    paint::shade(bounds, window);
                    paint::bar(bounds, answered, charge, busy, seconds, accent, window);
                });
            },
        );
        let side = width * 0.36;
        let pulse = 0.5 - 0.5 * (seconds * 1.8).cos();
        let logo = (!has_picture).then(|| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(brand::logo(side).opacity(0.8 + 0.2 * pulse))
        });
        div()
            .debug_selector(|| "installation-cover".into())
            .relative()
            .w(px(width))
            .h(px(height))
            .rounded(px(RADIUS))
            .bg(rgb(paint::NIGHT))
            .shadow(vec![BoxShadow {
                color: accent.opacity(0.06 + 0.05 * answered as f32),
                offset: point(px(0.), px(4.)),
                blur_radius: px(26.),
                spread_radius: px(0.),
            }])
            .child(scene.absolute().inset_0())
            .children(logo)
            .child(self.installation_cover_label(charge, cx))
            .child(div().absolute().inset_0().rounded(px(RADIUS)).border_1().border_color(
                if answered == ANSWERS { accent.opacity(0.55) } else { rgba(LINE).into() },
            ))
    }

    /// What is being asked and how much is done, over the bar.
    fn installation_cover_label(&self, charge: f32, cx: &App) -> Div {
        let answered = self.installation_layout.cover.answered;
        let before = answered as f32 - 1. + paint::soft(charge);
        let percent = (before.max(0.) / ANSWERS as f32 * 100.).round();
        let text = match answered {
            _ if self.installation_busy => match self.installation_layout.action {
                Some(Action::Add) => self.entry_text("adding"),
                _ => self.entry_text("installerRunning"),
            },
            ANSWERS => self.step_text("cover_ready"),
            _ => self.step_text(
                ["cover_action", "cover_program", "cover_name", "cover_location", "cover_proton"]
                    [answered],
            ),
        };
        div()
            .absolute()
            .left(px(paint::MARGIN))
            .right(px(paint::MARGIN))
            .bottom(px(paint::MARGIN + paint::BAR + 7.))
            .flex()
            .items_end()
            .justify_between()
            .gap(px(8.))
            .text_size(px(12. * self.preferences.scale))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(white())
            .child(div().min_w_0().truncate().child(text))
            .child(
                div()
                    .flex_shrink_0()
                    .text_color(rgb(palette(cx).accent))
                    .child(format!("{percent}%")),
            )
    }
}
