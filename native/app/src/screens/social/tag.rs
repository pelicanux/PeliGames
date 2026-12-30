//! The label sewn on the edge of the window, which opens the community. It is held to be moved
//! along the edge, and pulled to bring the panel. It is on the side without the dock.
use super::*;
use crate::navigation::Route;
use std::time::Instant;

const HEIGHT: f32 = 142.;
const WIDTH: f32 = 40.;
/// What of its width is under the edge, at rest.
const TUCKED: f32 = 11.;
/// On the right it is beside the scrollbar of the pages, which passes behind its threads.
const LANE: f32 = 19.;
const NARROW: f32 = 26.;
/// How much of it stays free over and under the label.
const FREE: f32 = 14.;
const OUT: Duration = Duration::from_millis(160);
/// The light that passes over the fabric, and how often.
const SHINE: Duration = Duration::from_millis(1100);
const REST: Duration = Duration::from_secs(8);
const BAND: f32 = 46.;
/// How far the mouse goes for it to be a movement, and for the label to be pulled.
const MOVED: f32 = 5.;
const PULLED: f32 = 46.;

const FABRIC: u32 = 0xf1e8d6;
const THREAD: u32 = 0xc4b69b;
const INK: u32 = 0x1c2430;

struct Held {
    from: Point<Pixels>,
    /// Where the label was, from 0 at the top to 1.
    place: f32,
    now: f32,
    moved: bool,
}

pub(crate) struct Tag {
    shell: WeakEntity<Shell>,
    out: Glide,
    shine: Option<Instant>,
    held: Option<Held>,
    _beat: Task<()>,
}

impl Tag {
    pub fn new(shell: WeakEntity<Shell>, cx: &mut Context<Self>) -> Self {
        let beat = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REST).await;
                let shone = this.update(cx, |tag, cx| {
                    let still = |shell: Entity<Shell>| shell.read(cx).preferences.reduce_motion;
                    // Nobody sees it in a window that is behind the others.
                    if cx.active_window().is_some() && !tag.shell.upgrade().is_none_or(still) {
                        tag.shine = Some(cx.background_executor().now());
                        cx.notify();
                    }
                });
                if shone.is_err() {
                    return;
                }
            }
        });
        Self { shell, out: Glide::default(), shine: None, held: None, _beat: beat }
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.held = None;
        self.out = Glide::default();
        if let Some(shell) = self.shell.upgrade() {
            shell.update(cx, |shell, cx| shell.toggle_social(window, cx));
        }
        cx.notify();
    }

    fn drag(
        &mut self,
        to: Point<Pixels>,
        room: f32,
        on_left: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(held) = &mut self.held else { return };
        let (x, y) = (f32::from(to.x - held.from.x), f32::from(to.y - held.from.y));
        let inwards = if on_left { x } else { -x };
        held.moved |= x.abs().max(y.abs()) > MOVED;
        if inwards > PULLED && inwards > y.abs() {
            self.open(window, cx);
            return;
        }
        if held.moved {
            held.now = (held.place + y / room.max(1.)).clamp(0., 1.);
            cx.notify();
        }
    }

    fn release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.held.take() else { return };
        if !held.moved {
            self.open(window, cx);
        } else if let Some(shell) = self.shell.upgrade() {
            shell.update(cx, |shell, cx| {
                shell.preferences.matrix.tag_place = held.now;
                shell.save_preferences(cx);
            });
        }
        cx.notify();
    }

    /// The fabric, with its thread and what is printed on it.
    fn label(&self, on_left: bool, shine: f32, look: Look) -> Div {
        let light = |from: f32, to: f32| {
            let stop = |alpha, at| linear_color_stop(white().opacity(alpha), at);
            linear_gradient(180., stop(from, 0.), stop(to, 1.))
        };
        let band = |top: f32, background: Background| {
            div().absolute().left_0().right_0().top(look.px(top)).h(look.px(BAND)).bg(background)
        };
        let top = -2. * BAND + shine * (HEIGHT + 2. * BAND);
        let weave = (0..(HEIGHT / 3.) as usize).map(|line| {
            let color = Hsla::from(rgb(THREAD)).opacity(0.2);
            div().absolute().left_0().right_0().top(look.px(line as f32 * 3.)).h(px(1.)).bg(color)
        });
        let name = icon_colored("pelisocial", rgb(INK)).w(look.px(13.)).h(look.px(80.));
        // Read from the inside of the window on both sides.
        let name = if on_left {
            name.with_transformation(Transformation::rotate(percentage(0.5)))
        } else {
            name
        };
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .rounded(look.px(3.))
            .bg(rgb(FABRIC))
            .children(weave)
            .child(
                div()
                    .absolute()
                    .inset(look.px(3.))
                    .rounded(look.px(2.))
                    .border_1()
                    .border_dashed()
                    .border_color(look.accent.opacity(0.75)),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right_0()
                    .w(look.px(if on_left { WIDTH - TUCKED } else { NARROW }))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(look.px(8.))
                    .child(icon_colored("matrix-people", rgb(INK)).size(look.px(18.)))
                    .child(name),
            )
            .when(shine > 0., |d| {
                d.child(band(top, light(0., 0.85))).child(band(top + BAND, light(0.85, 0.)))
            })
    }
}

impl Render for Tag {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(shell) = self.shell.upgrade() else { return div() };
        let s = shell.read(cx);
        let look = Look::of(s.preferences.scale, cx);
        let on_left = s.dock_position() == Position::Right;
        let still = s.preferences.reduce_motion;
        let now = cx.background_executor().now();
        let shine = self.shine.map_or(1., |start| {
            now.saturating_duration_since(start).as_secs_f32() / SHINE.as_secs_f32()
        });
        let shine = if shine < 1. { shine.max(0.001) } else { 0. };
        if shine > 0. || self.out.moving(now) {
            window.request_animation_frame();
        }
        let view = f32::from(window.viewport_size().height) - titlebar::HEIGHT;
        let room = view - (HEIGHT + 2. * FREE) * look.scale;
        let place = self.held.as_ref().map_or(s.preferences.matrix.tag_place, |held| held.now);
        let top = titlebar::HEIGHT + FREE * look.scale + room.max(0.) * place.clamp(0., 1.);
        let held = self.held.is_some();
        let out = if held { 1. } else { self.out.value(now) };
        let (width, side) = if on_left {
            (WIDTH, look.px(-TUCKED + (TUCKED - 3.) * out))
        } else {
            (NARROW, px(LANE) + look.px(2. * out))
        };
        let glow = 0.3 + 0.3 * out + 0.4 * (shine * std::f32::consts::PI).sin().max(0.);
        let edge = |d: Stateful<Div>| if on_left { d.left(side) } else { d.right(side) };
        let tag = edge(div().id("social"))
            .debug_selector(|| "social".into())
            .occlude()
            .focusable()
            .absolute()
            .top(px(top))
            .w(look.px(width))
            .h(look.px(HEIGHT))
            .rounded(look.px(3.))
            .shadow(vec![
                BoxShadow {
                    color: look.accent.opacity(glow),
                    offset: point(px(0.), px(0.)),
                    blur_radius: look.px(18.),
                    spread_radius: px(0.),
                },
                BoxShadow {
                    color: black().opacity(0.5),
                    offset: point(px(0.), look.px(3.)),
                    blur_radius: look.px(7.),
                    spread_radius: px(0.),
                },
            ])
            .cursor(if held { CursorStyle::ClosedHand } else { CursorStyle::PointingHand })
            .child(self.label(on_left, shine, look))
            .on_hover(cx.listener(move |s, over: &bool, _, cx| {
                let now = cx.background_executor().now();
                s.out.turn(f32::from(u8::from(*over)), (!still).then_some(OUT), now);
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, event: &MouseDownEvent, _, cx| {
                    let from = event.position;
                    s.held = Some(Held { from, place, now: place, moved: false });
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, window, cx| {
                if ["enter", "space"].contains(&event.keystroke.key.as_str()) {
                    cx.stop_propagation();
                    s.open(window, cx);
                }
            }));
        let threads = [0.2, 0.8].into_iter().filter(|_| !on_left).map(|at| {
            let thread = div().absolute().right_0().w(side + look.px(3.)).h(px(1.5));
            thread.top(px(top) + look.px(HEIGHT * at)).bg(look.accent.opacity(0.75))
        });
        // Beside the edge the mouse easily leaves the window, where elements hear nothing of it.
        let tag_entity = cx.entity();
        let follow = held.then(|| {
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let tag = tag_entity.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture {
                            let to = event.position;
                            tag.update(cx, |tag, cx| tag.drag(to, room, on_left, window, cx));
                        }
                    });
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                            tag_entity.update(cx, |tag, cx| tag.release(window, cx));
                        }
                    });
                },
            )
            .absolute()
            .inset_0()
            .cursor(CursorStyle::ClosedHand)
        });
        div().absolute().inset_0().overflow_hidden().child(tag).children(threads).children(follow)
    }
}

impl Shell {
    pub(crate) fn community_tag(&self, cx: &App) -> Option<Entity<Tag>> {
        let covered = matches!(self.route, Route::Community)
            && (self.community.settings.settings_modal.is_some()
                || self.community.channels.channel_settings_modal.is_some());
        let social = self.social.read(cx);
        (!social.is_open() && !covered).then(|| social.tag.clone())
    }
}
