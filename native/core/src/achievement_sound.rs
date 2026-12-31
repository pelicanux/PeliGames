//! The tune of a trophy, longer and richer the rarer it is. Made here, like those of the old
//! consoles: narrow square waves with a short echo.
use crate::achievements::Rarity;
use std::{
    f32::consts::{PI, TAU},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

/// When it starts, how long it is held, its number in the piano and how loud it is.
type Note = (f32, f32, i32, f32);

/// Loudest value of a sample; the notification chime reaches 0.08.
const PEAK: f32 = 0.1;
const DUTY: f32 = 0.25;
const ATTACK: f32 = 0.004;
/// What is still heard of a note after it was held.
const RELEASE: f32 = 0.12;
const ECHO: (f32, f32) = (0.11, 0.22);

const COMMON: &[Note] = &[(0., 0.07, 76, 0.5), (0.08, 0.22, 83, 0.55)];
const RARE: &[Note] = &[
    (0., 0.07, 72, 0.5),
    (0.08, 0.07, 76, 0.5),
    (0.16, 0.07, 79, 0.5),
    (0.24, 0.3, 84, 0.55),
    (0.24, 0.3, 76, 0.22),
];
const EPIC: &[Note] = &[
    (0., 0.08, 67, 0.5),
    (0.09, 0.08, 72, 0.5),
    (0.18, 0.08, 76, 0.5),
    (0.27, 0.14, 79, 0.5),
    (0.42, 0.08, 76, 0.5),
    (0.51, 0.55, 84, 0.55),
    (0.51, 0.55, 79, 0.25),
    (0.51, 0.55, 60, 0.3),
];
const LEGENDARY: &[Note] = &[
    (0., 0.1, 67, 0.5),
    (0.11, 0.1, 67, 0.5),
    (0.22, 0.1, 67, 0.5),
    (0.33, 0.28, 72, 0.55),
    (0.33, 0.28, 48, 0.35),
    (0.63, 0.13, 70, 0.5),
    (0.77, 0.13, 74, 0.5),
    (0.91, 0.9, 79, 0.55),
    (0.91, 0.9, 74, 0.28),
    (0.91, 0.9, 70, 0.24),
    (0.91, 0.9, 43, 0.35),
];

fn notes(rarity: Rarity) -> Vec<Note> {
    let mut notes = match rarity {
        Rarity::Common => COMMON,
        Rarity::Rare => RARE,
        Rarity::Epic => EPIC,
        Rarity::Legendary => LEGENDARY,
    }
    .to_vec();
    if rarity == Rarity::Legendary {
        // The sparkles over the last chord.
        notes.extend(
            (0..12).map(|index| {
                (1.05 + index as f32 * 0.06, 0.05, 91 + [0, 3, 7, 12][index % 4], 0.16)
            }),
        );
    }
    notes
}

fn samples(rarity: Rarity, rate: u32) -> Vec<f32> {
    let rate = rate as f32;
    let notes = notes(rarity);
    let end = notes.iter().map(|(start, held, ..)| start + held).fold(0., f32::max);
    let mut samples = vec![0f32; ((end + 0.45) * rate) as usize];
    let trembles = rarity >= Rarity::Epic;
    for (start, held, key, volume) in notes {
        let frequency = 440. * 2f32.powf((key - 69) as f32 / 12.);
        let length = held + RELEASE;
        let mut phase = 0f32;
        let first = (start * rate) as usize;
        for index in 0..(length * rate) as usize {
            let time = index as f32 / rate;
            let vibrato = if trembles && held > 0.3 { 1. + 0.006 * (time * 38.).sin() } else { 1. };
            phase = (phase + frequency * vibrato / rate).fract();
            let envelope = (time / ATTACK).min(1.)
                * (-(time - held * 0.5).max(0.) * 7.).exp()
                * (1. - time / length);
            // The first harmonics of the square wave: without the others it is not harsh.
            let wave: f32 = (1..9)
                .map(|harmonic| {
                    let harmonic = harmonic as f32;
                    (PI * harmonic * DUTY).sin() * (TAU * harmonic * (phase - DUTY / 2.)).cos()
                        / harmonic
                })
                .sum();
            if let Some(sample) = samples.get_mut(first + index) {
                *sample += wave * envelope * volume;
            }
        }
    }
    let (delay, repeated) = ECHO;
    let delay = (delay * rate) as usize;
    for index in delay..samples.len() {
        samples[index] += samples[index - delay] * repeated;
    }
    let loudest = samples.iter().fold(f32::EPSILON, |peak, value| peak.max(value.abs()));
    samples.iter_mut().for_each(|sample| *sample *= PEAK / loudest);
    samples
}

/// Plays the tune and returns at once. While one is playing the others are not heard.
pub fn play(rarity: Rarity) {
    static PLAYING: AtomicBool = AtomicBool::new(false);
    if PLAYING.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(move || {
        let mut seconds = 0.;
        let stream = crate::audio_output::play(|rate| {
            let samples = samples(rarity, rate);
            seconds = samples.len() as f32 / rate as f32;
            let mut samples = samples.into_iter();
            move || samples.next().unwrap_or(0.)
        });
        if stream.is_ok() {
            std::thread::sleep(Duration::from_secs_f32(seconds + 0.1));
        }
        drop(stream);
        PLAYING.store(false, Ordering::Release);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rarer_the_longer_and_none_is_loud_or_ends_abruptly() {
        const RATE: u32 = 24_000;
        let mut last = 0;
        for rarity in Rarity::ALL {
            let samples = samples(rarity, RATE);
            assert!(samples.len() > last && samples.len() < 3 * RATE as usize, "{rarity:?}");
            last = samples.len();
            let peak = samples.iter().fold(0f32, |peak, value| peak.max(value.abs()));
            assert!((peak - PEAK).abs() < 0.001);
            assert!(samples[0].abs() < 0.01 && samples[samples.len() - 1].abs() < 0.002);
        }
    }
}
