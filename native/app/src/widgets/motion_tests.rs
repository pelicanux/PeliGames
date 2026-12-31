//! How often the window is drawn for what never stops moving.
use super::{
    icons::loading_ring,
    progress_outline::{Progress, progress_outline},
};
use gpui::{
    Animation, AnimationExt, Context, Entity, ImageSource, InteractiveElement, IntoElement,
    ParentElement, Render, RenderImage, Styled, TestAppContext, VisualTestContext, Window, div,
    img, px, white,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const SECOND: Duration = Duration::from_secs(1);

#[derive(Clone, Copy)]
enum Moving {
    Ring { reduced: bool },
    RingOutOfSight,
    Outline,
    Gif,
    Short,
}

struct Page {
    moving: Moving,
    gif: Arc<RenderImage>,
    since: Instant,
    drawn: usize,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drawn += 1;
        let place = div().relative().size(px(40.)).flex_shrink_0();
        div()
            .h(px(200.))
            .overflow_hidden()
            .flex()
            .flex_col()
            .children(match self.moving {
                Moving::Ring { reduced } => vec![place.child(loading_ring(cx, px(20.), reduced))],
                Moving::RingOutOfSight => vec![
                    div().h(px(300.)).flex_shrink_0(),
                    place.child(loading_ring(cx, px(20.), false)),
                ],
                Moving::Outline => {
                    let progress = Progress::Unknown { since: self.since };
                    vec![place.child(progress_outline(progress, px(4.), white(), false))]
                }
                Moving::Gif => {
                    vec![
                        place.child(
                            img(ImageSource::Render(self.gif.clone()))
                                .size(px(20.))
                                .id("gif"),
                        ),
                    ]
                }
                Moving::Short => vec![place.child(div().with_animation(
                    "short",
                    Animation::new(SECOND),
                    |d, t| d.opacity(t),
                ))],
            })
    }
}

/// Two frames, each one for a fifth of a second.
fn gif() -> Arc<RenderImage> {
    let delay = image::Delay::from_numer_denom_ms(200, 1);
    let frame = || image::Frame::from_parts(image::RgbaImage::new(2, 2), 0, 0, delay);
    Arc::new(RenderImage::new(vec![frame(), frame()]))
}

fn page(moving: Moving, cx: &mut TestAppContext) -> (Entity<Page>, &mut VisualTestContext) {
    let (page, cx) = cx.add_window_view(|_, _| Page {
        moving,
        gif: gif(),
        since: Instant::now(),
        drawn: 0,
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (page, cx)
}

/// How many times it is drawn in a second.
fn rate(page: &Entity<Page>, cx: &mut VisualTestContext) -> usize {
    page.update(cx, |page, _| page.drawn = 0);
    cx.executor().advance_clock(SECOND);
    cx.run_until_parked();
    page.read_with(cx, |page, _| page.drawn)
}

#[gpui::test]
fn what_never_stops_is_drawn_about_thirty_times_per_second(cx: &mut TestAppContext) {
    for moving in [Moving::Ring { reduced: false }, Moving::Outline] {
        let (page, cx) = page(moving, cx);
        let rate = rate(&page, cx);
        assert!((28..=31).contains(&rate), "{rate}");
    }
}

#[gpui::test]
fn a_gif_is_drawn_when_its_frame_changes(cx: &mut TestAppContext) {
    let (page, cx) = page(Moving::Gif, cx);
    let rate = rate(&page, cx);
    assert!((4..=7).contains(&rate), "{rate}");
}

#[gpui::test]
fn nothing_is_drawn_for_what_is_out_of_sight_or_still(cx: &mut TestAppContext) {
    for moving in [Moving::RingOutOfSight, Moving::Ring { reduced: true }] {
        let (page, cx) = page(moving, cx);
        assert_eq!(rate(&page, cx), 0);
    }
}

#[gpui::test]
fn an_inactive_window_stops_and_goes_on_later(cx: &mut TestAppContext) {
    let (page, cx) = page(Moving::Ring { reduced: false }, cx);
    cx.deactivate_window();
    rate(&page, cx);
    assert_eq!(rate(&page, cx), 0);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    assert!(rate(&page, cx) >= 28);

    cx.update(|window, _| window.keep_moving_while_inactive());
    cx.deactivate_window();
    assert!(rate(&page, cx) >= 28);
}

/// The frames of the screen, which the tests do not have, are the ones that a short one waits for.
#[gpui::test]
fn a_short_animation_does_not_use_the_slow_frames(cx: &mut TestAppContext) {
    let (page, cx) = page(Moving::Short, cx);
    assert_eq!(rate(&page, cx), 0);
}
