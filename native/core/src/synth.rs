//! What the sounds made by the launcher are made of: the narrow square wave of the old consoles,
//! a soft voice, noise and a knock.
use std::f32::consts::{PI, TAU};

/// When it starts, how long it is held, its number in the piano and how loud it is.
pub(crate) type Note = (f32, f32, i32, f32);

const DUTY: f32 = 0.25;
const ATTACK: f32 = 0.004;
/// What is still heard of a note after it was held.
const RELEASE: f32 = 0.12;

fn frequency(key: i32) -> f32 {
    440. * 2f32.powf((key - 69) as f32 / 12.)
}

/// A sound being made, in samples of one channel.
pub(crate) struct Track {
    rate: f32,
    samples: Vec<f32>,
}

impl Track {
    pub fn new(seconds: f32, rate: u32) -> Self {
        let rate = rate as f32;
        Self { rate, samples: vec![0.; (seconds * rate) as usize] }
    }

    /// Adds `wave`, which receives the time since `start`, for `length` seconds.
    fn add(&mut self, start: f32, length: f32, mut wave: impl FnMut(f32) -> f32) {
        let first = (start * self.rate) as usize;
        for index in 0..(length * self.rate) as usize {
            if let Some(sample) = self.samples.get_mut(first + index) {
                *sample += wave(index as f32 / self.rate);
            }
        }
    }

    pub fn square(&mut self, (start, held, key, volume): Note, trembles: bool) {
        let (length, step) = (held + RELEASE, frequency(key) / self.rate);
        let mut phase = 0f32;
        self.add(start, length, |time| {
            let vibrato = if trembles && held > 0.3 { 1. + 0.006 * (time * 38.).sin() } else { 1. };
            phase = (phase + step * vibrato).fract();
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
            wave * envelope * volume
        });
    }

    /// A voice that comes and goes slowly.
    pub fn soft(&mut self, (start, held, key, volume): Note) {
        let pitch = TAU * frequency(key);
        self.add(start, held, |time| {
            let swell = (PI * time / held).sin().powi(2);
            let wave = (pitch * time).sin() + 0.35 * (pitch * 2.003 * time).sin();
            wave * swell * volume
        });
    }

    /// Wind or static. `brightness`, from 0 to 1, goes from the first value to the second, and the
    /// loudest moment is at `peak`, a part of the length.
    pub fn noise(
        &mut self,
        (start, length): (f32, f32),
        brightness: (f32, f32),
        peak: f32,
        volume: f32,
    ) {
        let (mut seed, mut value) = (0x2545_f491_u32, 0f32);
        self.add(start, length, |time| {
            // Xorshift: the same noise every time.
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let place = time / length;
            let bright = brightness.0 + (brightness.1 - brightness.0) * place;
            value += (seed as f32 / u32::MAX as f32 * 2. - 1. - value) * bright;
            let level = if place < peak { place / peak } else { (1. - place) / (1. - peak) };
            value * level * volume
        });
    }

    /// Something heavy that arrives, with a tone that falls.
    pub fn knock(&mut self, start: f32, pitch: f32, volume: f32) {
        let mut phase = 0f32;
        let rate = self.rate;
        self.add(start, 0.25, |time| {
            phase += pitch * (1. + 1.5 * (-time * 60.).exp()) / rate;
            (TAU * phase).sin() * (-time * 24.).exp() * (1. - time / 0.25) * volume
        });
    }

    pub fn echo(&mut self, delay: f32, repeated: f32) {
        let delay = (delay * self.rate) as usize;
        for index in delay..self.samples.len() {
            self.samples[index] += self.samples[index - delay] * repeated;
        }
    }

    /// Lets the last `seconds` go to silence.
    pub fn fade(&mut self, seconds: f32) {
        let count = ((seconds * self.rate) as usize).max(1);
        for (index, sample) in self.samples.iter_mut().rev().take(count).enumerate() {
            *sample *= index as f32 / count as f32;
        }
    }

    /// The samples, the loudest one with `peak`.
    pub fn finish(mut self, peak: f32) -> Vec<f32> {
        let loudest = self.samples.iter().fold(f32::EPSILON, |peak, value| peak.max(value.abs()));
        self.samples.iter_mut().for_each(|sample| *sample *= peak / loudest);
        self.samples
    }
}
