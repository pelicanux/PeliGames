//! The short openings of the full-screen mode: how long each one takes and how it sounds. What is
//! seen is drawn by the interface, which follows the same moments.
use crate::synth::{Note, Track};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Opening {
    /// A cartridge goes into the console.
    Cartridge,
    /// An old television is turned on.
    Television,
    /// A coin falls into an arcade machine.
    Arcade,
    /// A pelican crosses the night.
    Flight,
}

/// Loudest value of a sample; the one of the trophies is 0.1.
const PEAK: f32 = 0.11;
/// How long the sound takes to go when it is interrupted.
const FADE: f32 = 0.04;

impl Opening {
    pub const ALL: [Self; 4] = [Self::Cartridge, Self::Television, Self::Arcade, Self::Flight];

    pub fn length(self) -> Duration {
        Duration::from_millis(match self {
            Self::Cartridge => 2_800,
            Self::Television => 2_600,
            Self::Arcade => 2_900,
            Self::Flight => 3_200,
        })
    }

    /// The second when it happens: the cartridge clicks in, the picture appears, the coin is
    /// accepted or the pelican becomes the logo.
    pub fn moment(self) -> f32 {
        match self {
            Self::Cartridge => 0.75,
            Self::Television => 0.9,
            Self::Arcade => 0.65,
            Self::Flight => 1.75,
        }
    }

    fn samples(self, rate: u32) -> Vec<f32> {
        let mut track = Track::new(self.length().as_secs_f32(), rate);
        let moment = self.moment();
        let tune = |track: &mut Track, notes: &[Note]| {
            for (start, held, key, volume) in notes {
                track.square((moment + start, *held, *key, *volume), true);
            }
        };
        match self {
            Self::Cartridge => {
                track.noise((0.3, moment - 0.3), (0.05, 0.4), 0.9, 0.25);
                track.knock(moment, 95., 1.);
                track.noise((moment, 0.035), (0.9, 0.5), 0.05, 1.1);
                track.noise((moment + 0.07, 0.025), (0.9, 0.6), 0.05, 0.6);
                tune(
                    &mut track,
                    &[
                        (0.3, 0.09, 64, 0.45),
                        (0.4, 0.09, 69, 0.45),
                        (0.5, 0.09, 73, 0.45),
                        (0.6, 0.9, 76, 0.5),
                        (0.6, 0.9, 69, 0.3),
                        (0.6, 0.9, 45, 0.35),
                    ],
                );
                track.echo(0.13, 0.25);
            }
            Self::Television => {
                track.knock(0.12, 70., 1.);
                track.noise((0.12, 0.02), (1., 0.8), 0.05, 0.9);
                track.noise((0.2, moment - 0.1), (0.8, 0.6), 0.2, 0.3);
                tune(
                    &mut track,
                    &[
                        (0.05, 0.12, 67, 0.45),
                        (0.2, 0.12, 74, 0.45),
                        (0.35, 0.9, 71, 0.45),
                        (0.35, 0.9, 62, 0.3),
                        (0.35, 0.9, 43, 0.35),
                    ],
                );
                track.echo(0.15, 0.2);
            }
            Self::Arcade => {
                tune(
                    &mut track,
                    &[
                        // The coin.
                        (0., 0.05, 92, 0.45),
                        (0.06, 0.25, 99, 0.5),
                        (0.4, 0.07, 60, 0.45),
                        (0.5, 0.07, 64, 0.45),
                        (0.6, 0.07, 67, 0.45),
                        (0.7, 0.07, 72, 0.5),
                        (0.8, 0.07, 67, 0.45),
                        (0.9, 0.8, 76, 0.5),
                        (0.9, 0.8, 72, 0.28),
                        (0.9, 0.8, 48, 0.35),
                    ],
                );
                track.knock(moment + 0.02, 120., 0.5);
                track.echo(0.1, 0.2);
            }
            Self::Flight => {
                for (start, key) in [(0., 50), (0.1, 57), (0.3, 62), (0.5, 66)] {
                    track.soft((start, 2.6, key, 0.2));
                }
                for wing in 0..4 {
                    track.noise((0.1 + wing as f32 * 0.42, 0.34), (0.02, 0.08), 0.4, 0.9);
                }
                for (index, key) in [74, 78, 81, 86, 90].into_iter().enumerate() {
                    track.soft((moment + index as f32 * 0.07, 0.9, key, 0.16));
                }
                track.echo(0.19, 0.35);
            }
        }
        // Nothing is cut where it ends.
        track.fade(0.25);
        track.finish(PEAK)
    }
}

/// The sound of an opening, heard until this is dropped.
pub struct Playing(Arc<AtomicBool>);

impl Drop for Playing {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

/// Plays the sound from now on and returns at once. Without a sound output nothing happens.
pub fn play(opening: Opening) -> Playing {
    let (stop, since) = (Arc::new(AtomicBool::new(false)), Instant::now());
    let stopped = stop.clone();
    std::thread::spawn(move || {
        let stream = crate::audio_output::play(|rate| {
            let samples = opening.samples(rate);
            // What is seen did not wait for the output to open.
            let late = (since.elapsed().as_secs_f32() * rate as f32) as usize;
            let mut samples = samples.into_iter().skip(late);
            let (mut level, step) = (1f32, 1. / (FADE * rate as f32));
            let stopped = stopped.clone();
            move || {
                if stopped.load(Ordering::Relaxed) {
                    level = (level - step).max(0.);
                }
                samples.next().unwrap_or(0.) * level
            }
        });
        if stream.is_ok() {
            while !stopped.load(Ordering::Acquire) && since.elapsed() < opening.length() {
                std::thread::sleep(Duration::from_millis(20));
            }
            // For the fade to be heard.
            std::thread::sleep(Duration::from_secs_f32(FADE * 2.));
        }
    });
    Playing(stop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_opening_is_short_and_its_sound_is_neither_loud_nor_cut() {
        const RATE: u32 = 24_000;
        for opening in Opening::ALL {
            let length = opening.length().as_secs_f32();
            assert!(length <= 3.5 && opening.moment() < length / 1.5, "{opening:?}");
            let samples = opening.samples(RATE);
            assert_eq!(samples.len(), (length * RATE as f32) as usize);
            let peak = samples.iter().fold(0f32, |peak, value| peak.max(value.abs()));
            assert!((peak - PEAK).abs() < 0.001);
            assert!(samples[0].abs() < 0.01 && samples[samples.len() - 1].abs() < 0.001);
        }
    }
}
