//! How long the window takes to be drawn, over a private profile with made-up games and messages.
//! It needs a GPU, no display server, and runs only when asked for:
//! `cargo test -p peligames-native --features ui-tests drawing_cost -- --ignored --nocapture`
use crate::{
    navigation::{NavDestination, Route, SettingsPage},
    screens::welcome::captures::{Studio, conversation, converse},
    state::Shell,
};
use gpui::{Context, Modifiers, VisualTestContext, point, px, size};
use peligames_desktop::matrix::TimelineItem;
use std::time::{Duration, Instant};

const TIMES: usize = 120;
const MESSAGES: usize = 300;

/// The middle value, in milliseconds.
fn typical(mut measure: impl FnMut() -> Duration) -> f64 {
    let mut times: Vec<_> = (0..TIMES).map(|_| measure()).collect();
    times.sort();
    times[TIMES / 2].as_secs_f64() * 1000.
}

fn draw(cx: &mut VisualTestContext) -> Duration {
    cx.update(|window, cx| {
        let start = Instant::now();
        window.draw(cx).clear();
        start.elapsed()
    })
}

fn report(studio: &mut Studio, name: &str, change: impl FnOnce(&mut Shell, &mut Context<Shell>)) {
    studio.change(change);
    studio.settle();
    let cx = &mut studio.cx;
    let drawing = typical(|| draw(cx));
    let sending = typical(|| {
        cx.update(|window, _| {
            let start = Instant::now();
            let _ = window.capture();
            start.elapsed()
        })
    });
    // Two points of the same place, so that nothing under the pointer changes.
    let mut side = 0.;
    let moving = typical(|| {
        side = 1. - side;
        let start = Instant::now();
        cx.simulate_mouse_move(point(px(700. + side), px(20.)), None, Modifiers::default());
        start.elapsed()
    });
    println!(
        "{name:<28} desenho {drawing:6.2} ms | envio {sending:6.2} ms | mouse {moving:6.2} ms"
    );
}

fn long_conversation() -> peligames_desktop::matrix::SyncResult {
    let mut sync = conversation();
    let events = &mut sync.joined[0].timeline_events;
    let said: Vec<_> = events.drain(..).collect();
    events.extend((0..MESSAGES).filter_map(|index| {
        let TimelineItem::Message(message) = &said[index % said.len()] else {
            return None;
        };
        let mut message = message.clone();
        message.id = format!("$demo{index}");
        message.ts += (index / said.len()) as i64 * 3_600_000;
        Some(TimelineItem::Message(message))
    }));
    sync
}

#[test]
#[ignore = "measures the time of the drawings"]
fn drawing_cost() {
    let mut studio = Studio::new(3);
    studio.cx.simulate_resize(size(px(1280.), px(720.)));
    report(&mut studio, "biblioteca, grade", |s, _| {
        s.library_runtime.draws_all = false
    });
    report(&mut studio, "biblioteca, lista", |s, _| {
        s.preferences.library_list = true
    });
    report(&mut studio, "instalar", |s, cx| {
        s.preferences.library_list = false;
        s.navigate(Route::Install, cx);
    });
    report(&mut studio, "Add-on Hub", |s, cx| {
        s.navigate(Route::AddonHub, cx)
    });
    report(&mut studio, "ajustes, interface", |s, cx| {
        s.activate_navigation(NavDestination::Settings(SettingsPage::Interface), cx);
    });
    report(&mut studio, "sala de troféus", |s, cx| {
        s.navigate(Route::Trophies, cx)
    });
    report(&mut studio, "conversa, 300 mensagens", |s, _| {
        converse(s, long_conversation());
        s.route = Route::Community;
    });
    report(&mut studio, "detalhes do jogo", |s, cx| {
        s.navigate(Route::Library, cx);
        s.library_open(0, cx);
    });
    report(&mut studio, "biblioteca com PeliSocial", |s, cx| {
        s.navigate(Route::Library, cx);
        s.social
            .update(cx, |social, cx| social.visit("@ana:example.org".into(), cx));
    });
}
