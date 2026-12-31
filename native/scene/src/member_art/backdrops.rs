//! What moves behind the card of a member. The texts are on the left and the subject on the right.
use super::*;

pub(super) fn draw(motion: Motion, canvas: &mut Canvas, focus: f32, seconds: f64) {
    match motion {
        Motion::Orbit => orbit(canvas, focus, seconds),
        Motion::BlackHole => black_hole(canvas, focus, seconds),
        Motion::Psychedelic => psychedelic(canvas, focus, seconds),
        Motion::Aura => aura(canvas, focus, seconds),
    }
}

/// Clouds from a few waves, from 0 to 1.
fn cloud(x: f32, y: f32) -> f32 {
    let wide = (x * 1.3 + (y * 1.9).sin() * 1.4).sin() + (y * 2.3 - (x * 0.8).cos() * 1.7).sin();
    let fine = (x * 3.7 + y * 2.9 + (x * 2.1).sin()).sin() * (y * 4.3 - x * 1.7).cos();
    0.5 + 0.19 * wide + 0.12 * fine
}

fn stars(canvas: &mut Canvas, seconds: f64) {
    let (width, height) = (canvas.width as f32, canvas.height as f32);
    let count = (width / 9.).clamp(12., 90.) as usize;
    for index in 0..count {
        let [x, y] = [scattered(index, 0.618) * width, scattered(index, 0.414) * height];
        let pace = 1.6 + 2.4 * scattered(index, 0.29) as f64;
        let shine = 0.5 + 0.5 * (angle(seconds, pace) + index as f32).sin();
        let radius = (height / 60.).max(1.) * if index % 6 == 0 { 1. } else { 0.65 };
        canvas.spark(x, y, radius, color(0xebf2ff), 0.25 + 0.7 * shine);
    }
}

fn orbit(canvas: &mut Canvas, focus: f32, seconds: f64) {
    let height = canvas.height as f32;
    let drift = angle(seconds, 40.).sin() * 0.3;
    let clouds = |x: f32, y: f32| {
        let (x, y) = (x / height * 1.4 + drift, y / height * 1.4);
        [cloud(x, y), cloud(y + 4., x * 0.8)]
    };
    let [deep, violet, blue] = [0x070a1e, 0x3a1c78, 0x1f6fc0].map(color);
    canvas.fill_smooth(4, clouds, |[first, second]| {
        mix(mix(deep, violet, step(0.35, 0.8, first)), blue, 0.75 * step(0.5, 0.9, second))
    });
    stars(canvas, seconds);

    // A shooting star now and then.
    let fall = turn(seconds, 5.) * 5.;
    if fall < 0.7 {
        let head = (focus - height * 1.9 + fall * height * 2.6, height * (0.05 + fall * 0.9));
        for index in 0..24 {
            let back = index as f32 * height * 0.028;
            let strength = (1. - index as f32 / 24.) * ((0.7 - fall) * 6.).min(1.);
            let radius = (height / 45.).max(0.8);
            canvas.spark(head.0 - back, head.1 - back * 0.35, radius, [1.; 3], strength);
        }
    }

    let (radius, middle) = (height * 0.27, height * 0.46);
    // The rings lean, and go behind the planet on the far side.
    let ring = |near: bool| {
        let fine = 1.2 / radius;
        move |dx: f32, dy: f32| {
            let (dx, dy) = (dx / radius, dy / radius);
            let (along, across) = (dx * 0.96 - dy * 0.28, dx * 0.28 + dy * 0.96);
            let far = along.hypot(across * 4.2);
            let solid = step(1.35, 1.35 + 3. * fine, far) * step(1.95, 1.95 - 3. * fine, far);
            let gap = 1. - 0.6 * step(0.07, 0.02, (far - 1.68).abs());
            let light = 0.8 + 0.2 * (across.atan2(along) * 3. - angle(seconds, 6.)).sin();
            let tint = mix(color(0xffe1aa), color(0xaa78e6), (far - 1.35) / 0.6);
            (tint.map(|part| part * light), if (across > 0.) == near { solid * gap } else { 0. })
        }
    };
    canvas.stamp(focus, middle, radius * 2., ring(false));
    canvas.ball(focus, middle, radius, color(0xffc27a), color(0x7a2f6a));
    canvas.stamp(focus, middle, radius * 2., ring(true));
    let around = angle(seconds, 9.);
    let moon = (focus + around.cos() * height * 0.95, middle + around.sin() * height * 0.3);
    if around.sin() > 0. || (moon.0 - focus).abs() > radius * 1.2 {
        canvas.ball(moon.0, moon.1, height * 0.06, color(0xe8f4ff), color(0x4a5f9a));
    }
}

fn black_hole(canvas: &mut Canvas, focus: f32, seconds: f64) {
    let (height, middle) = (canvas.height as f32, canvas.height as f32 * 0.5);
    let (deep, wine) = (color(0x05030c), color(0x3a0f3a));
    canvas.fill_smooth(
        4,
        |x, y| [cloud(x / height * 1.2, y / height * 1.2)],
        |[clouds]| mix(deep, wine, step(0.4, 0.85, clouds)),
    );
    stars(canvas, seconds);
    let radius = height * 0.24;
    let spin = angle(seconds, 2.4);
    canvas.stamp(focus, middle, height * 1.3, |dx, dy| {
        let (dx, dy) = (dx / radius, dy / radius);
        let far = dx.hypot(dy);
        let (flat, lean) = (dx.hypot(dy * 3.6), (dy * 3.6).atan2(dx));
        let streaks = 0.55 + 0.45 * (lean * 3. + flat * 3.4 - spin).sin();
        let disk = (-((flat - 2.2) / 0.85).powi(2)).exp() * streaks;
        // The far side of the disk goes behind the hole.
        let hidden = dy < 0. && far < 1.;
        let disk = if hidden { 0. } else { (disk * 1.3).min(1.) };
        let halo = (-(far - 1.08).abs() / 0.14).exp();
        let hole = step(1.02, 0.94, far);
        let light = mix(color(0xff5a1e), color(0xfff0c0), disk * disk);
        let around = mix(color(0xffb060), [0.; 3], hole);
        let solid = disk.max(hole).max(halo);
        (mix(around, light, disk), solid)
    });
}

fn psychedelic(canvas: &mut Canvas, focus: f32, seconds: f64) {
    let height = canvas.height as f32;
    let [slow, fast] = [9., 4.5].map(|period| angle(seconds, period));
    let shift = turn(seconds, 9.);
    let waves = |x: f32, y: f32| {
        let far = ((x - focus) / height).hypot(y / height - 0.5);
        let (x, y) = (x / height * 2.4, y / height * 3.);
        let first = (x + 2. * (y + slow).sin()).sin();
        [first + (y * 1.7 + 1.5 * (x * 0.9 - slow).cos()).sin() + (far * 7.5 - fast).sin()]
    };
    let dark = color(0x2a0a4a);
    canvas.fill_smooth(3, waves, |[wave]| {
        let shade = 0.8 + 0.2 * (0.5 + 0.5 * (wave * 7.).sin());
        let line = 0.85 * step(0.93, 0.99, 0.5 + 0.5 * (wave * 9. - fast).sin());
        let tint = vivid((wave * 0.17 + 1. + shift).fract()).map(|part| part * shade);
        mix(tint, dark, line)
    });
}

fn aura(canvas: &mut Canvas, focus: f32, seconds: f64) {
    let (width, height) = (canvas.width as f32, canvas.height as f32);
    let [slow, fast] = [4., 2.].map(|period| angle(seconds, period));
    let beat = 1.15 + 0.12 * angle(seconds, 0.9).sin();
    let [night, violet, gold] = [0x1a1140, 0x4a2fb8, 0xffd050].map(color);
    let light = |x: f32, y: f32| {
        let (dx, dy) = ((x - focus) / height, y / height - 0.5);
        let around = dy.atan2(dx);
        let far = dx.hypot(dy * 1.3) * 1.6;
        let rays = 0.5 + 0.5 * (around * 34. + (around * 9. + slow).sin() * 3. + fast).sin();
        [rays * step(0.35, 1.4, far), (-far * 3.).exp() * beat]
    };
    canvas.fill_smooth(2, light, |[rays, core]| add(mix(night, violet, rays), gold, core));
    for index in 0..(width / 26.).clamp(5., 26.) as usize {
        let past = (turn(seconds, 2. + 1.6 * scattered(index, 0.37) as f64)
            + scattered(index, 0.618))
        .fract();
        let x = width * scattered(index, 0.414);
        let radius = (height * (0.012 + 0.014 * scattered(index, 0.73))).max(0.8);
        canvas.spark(x, height * (1.1 - 1.2 * past), radius, color(0xfff096), 0.9);
    }
}
