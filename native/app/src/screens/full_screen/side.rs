//! A panel that comes in from the right with a few choices: the titles of the top, the filter,
//! the appearance or something of the community.
//! Each one says its lines; this gives them their places and the focus.
use super::{
    FullScreen, arrange, filter,
    metrics::{HEADER, HINTS, Metrics, SECTION},
    opening,
    roll::Roll,
};
use crate::widgets::{
    focus_nav::{FocusNav, Target},
    glide::Glide,
    palette,
};
use gpui::{prelude::*, *};
use peligames_desktop::navigation_sound::Tone;
use std::time::Duration;

pub(super) const WIDTH: f32 = 400.;
const PADDING: f32 = 24.;
/// How wide a line is.
pub(super) const LINE: f32 = WIDTH - 2. * PADDING;
const GAP: f32 = 8.;
const SLIDE: Duration = Duration::from_millis(180);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Arrange,
    Filter,
    Appearance,
    /// What is shown when the launcher comes to the mode.
    Opening,
    /// The status that the friends see.
    Status,
    /// A friend, by the account.
    Person(String),
    /// A post, by its id.
    Post(String),
    Compose,
}

pub(super) struct Side {
    pub kind: Kind,
    pub nav: FocusNav,
    slide: Glide,
    roll: Roll,
}

impl FullScreen {
    pub(super) fn open_side(&mut self, kind: Kind, cx: &App) {
        self.community.open_panel();
        let start = if self.reduced { 1. } else { 0. };
        self.side = Some(Side {
            kind,
            nav: FocusNav::default(),
            slide: Glide::between(start, 1., SLIDE, cx.background_executor().now()),
            roll: Roll::default(),
        });
    }

    pub(super) fn confirm_in_side(&mut self, id: &SharedString, cx: &mut Context<Self>) -> bool {
        if id == super::appearance::JOIN {
            cx.emit(super::Event::Join);
            return true;
        }
        match self.side.as_ref().map(|side| side.kind.clone()) {
            Some(Kind::Arrange) => self.arrange(id, cx),
            Some(Kind::Filter) => self.filter(id),
            Some(Kind::Appearance) => self.dress(id, cx),
            Some(Kind::Opening) => self.confirm_opening(id, cx),
            Some(Kind::Status) => self.confirm_status(id, cx),
            Some(Kind::Person(user)) => self.confirm_person(&user, id, cx),
            Some(Kind::Post(post)) => self.confirm_post(post, id, cx),
            Some(Kind::Compose) => self.confirm_compose(id, cx),
            None => false,
        }
    }

    pub(super) fn side_layer(
        &mut self,
        metrics: &Metrics,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let shell = self.shell.upgrade()?;
        let kind = self.side.as_ref()?.kind.clone();
        let s = shell.read(cx);
        let named = |name: &'static str, lines| Some((name, self.text(name, cx), lines));
        let content = match &kind {
            Kind::Appearance => named("appearance", self.appearance_lines(s, metrics, cx)),
            Kind::Arrange => named("arrange", arrange::lines(s, cx)),
            Kind::Filter => named("filter", filter::lines(s, &self.library.filter, metrics, cx)),
            Kind::Opening => named("opening", opening::lines(s, cx)),
            Kind::Status => named("status", self.status_lines(s, cx)),
            Kind::Compose => named("new_post", self.compose_lines(s, cx)),
            Kind::Person(user) => {
                self.person_lines(s, user, cx).map(|(name, lines)| ("person", name, lines))
            }
            Kind::Post(id) => {
                self.post_lines(s, id, metrics, cx).map(|(name, lines)| ("post", name, lines))
            }
        };
        let Some((name, title, lines)) = content else {
            // Who it was about left, or the post was deleted.
            self.stop_writing();
            self.side = None;
            return None;
        };
        let picture = match &kind {
            Kind::Post(id) => self.post_stage(s, id, metrics, cx),
            _ => None,
        };
        let side = self.side.as_mut()?;
        let now = cx.background_executor().now();
        if side.slide.moving(now) {
            window.request_animation_frame();
        }
        let shown = side.slide.value(now);

        let width = metrics.px(LINE);
        let mut cursor = metrics.of(GAP);
        let areas: Vec<_> = lines
            .iter()
            .map(|line| {
                let height = metrics.of(line.height());
                let area =
                    Bounds::new(point(metrics.px(PADDING), px(cursor)), size(width, px(height)));
                cursor += height + metrics.of(GAP);
                area
            })
            .collect();
        let targets = lines.iter().zip(&areas).flat_map(|(line, &area)| line.places(area));
        let targets = targets.map(|(id, area)| Target { id, group: "side", area }).collect();
        side.nav.sync(targets);
        let top = metrics.px(HEADER);
        let view = px(metrics.height) - top - metrics.px(HINTS);
        side.roll.follow(side.nav.current(), view.into());
        let focused = side.nav.current().map(|target| target.id.clone());
        let scroll = side.roll.scroll.clone();
        let content: Vec<_> = lines
            .into_iter()
            .zip(areas)
            .flat_map(|(line, area)| self.line(line, area, focused.as_ref(), metrics, cx))
            .collect();
        let colors = palette(cx);
        let panel = div()
            .id("full-screen-side")
            .debug_selector(move || format!("full-screen-side-{name}"))
            .occlude()
            .absolute()
            .top_0()
            .bottom_0()
            .right(metrics.px(WIDTH) * (shown - 1.))
            .w(metrics.px(WIDTH))
            .border_l_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.background))
            .child(
                div()
                    .h(top)
                    .px(metrics.px(PADDING))
                    .flex()
                    .items_center()
                    .text_size(metrics.px(SECTION + 2.))
                    .font_weight(FontWeight::BOLD)
                    .child(div().min_w_0().truncate().child(title)),
            )
            .child(
                div()
                    .id("full-screen-side-list")
                    .w_full()
                    .h(view)
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .child(
                        div().relative().w_full().h(px(cursor + metrics.of(GAP))).children(content),
                    ),
            );
        Some(
            div()
                .id("full-screen-side-veil")
                .occlude()
                .absolute()
                .top_0()
                .bottom(metrics.px(HINTS))
                .left_0()
                .w_full()
                .bg(Hsla::from(rgba(0x00000080)).opacity(shown))
                .on_click(cx.listener(|s, _, _, cx| {
                    if s.side.take().is_some() {
                        s.sound(Tone::Back, cx);
                        cx.notify();
                    }
                }))
                .children(picture)
                .child(panel)
                .into_any_element(),
        )
    }
}
