//! The sounds of moving through a screen without a mouse: short, quiet and made here.
//!
//! One thread keeps the output open while there is something to play and closes it afterwards, so
//! that opening the device neither delays a sound nor holds the interface.
use std::{
    f32::consts::TAU,
    sync::{
        Arc, Mutex, OnceLock, PoisonError,
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// The focus went to another place.
    Move,
    Confirm,
    Back,
}

/// How long the output stays open waiting for another sound.
const IDLE: Duration = Duration::from_secs(3);
/// Loudest value of a sample; the notification chime reaches 0.08.
const PEAK: f32 = 0.04;
const ATTACK: f32 = 0.002;

impl Tone {
    /// When each note starts, its frequency and how long it takes to fade, in seconds and hertz.
    fn notes(self) -> &'static [(f32, f32, f32)] {
        match self {
            Self::Move => &[(0., 1174.66, 0.035)],
            Self::Confirm => &[(0., 783.99, 0.05), (0.045, 1174.66, 0.08)],
            Self::Back => &[(0., 783.99, 0.05), (0.045, 523.25, 0.08)],
        }
    }

    fn samples(self, rate: u32) -> Vec<f32> {
        let rate = rate as f32;
        let end = self.notes().iter().map(|(start, _, fade)| start + fade);
        let mut samples = vec![0.; (end.fold(0., f32::max) * rate) as usize];
        for &(start, frequency, fade) in self.notes() {
            let start = (start * rate) as usize;
            for (index, sample) in samples.iter_mut().skip(start).enumerate() {
                let time = index as f32 / rate;
                if time >= fade {
                    break;
                }
                let envelope = (time / ATTACK).min(1.) * (1. - time / fade).powi(2);
                // The first odd harmonics: the colour of a square wave without its harshness.
                let wave = |harmonic: f32| (TAU * frequency * harmonic * time).sin() / harmonic;
                *sample += PEAK * envelope * (wave(1.) + wave(3.) * 0.6) / 1.2;
            }
        }
        samples
    }
}

/// What the output is playing, shared with the thread that asks for sounds.
#[derive(Default)]
struct Voice {
    samples: Vec<f32>,
    position: usize,
}

impl Voice {
    fn next(&mut self) -> f32 {
        let value = self.samples.get(self.position).copied().unwrap_or(0.);
        self.position += 1;
        value
    }

    /// A held key asks faster than the sound lasts: the one playing ends before another starts.
    /// Confirming and going back answer something the person did and always play.
    fn start(&mut self, tone: Tone, rate: u32) {
        if tone != Tone::Move || self.position >= self.samples.len() {
            self.samples = tone.samples(rate);
            self.position = 0;
        }
    }
}

/// Asks for the sound and returns at once. Without a sound output nothing happens.
pub fn play(tone: Tone) {
    static PLAYER: OnceLock<SyncSender<Tone>> = OnceLock::new();
    let player = PLAYER.get_or_init(|| {
        // One request waits at most: sounds late for what they announce are dropped.
        let (sender, receiver) = sync_channel(1);
        std::thread::spawn(move || run(&receiver));
        sender
    });
    let _ = player.try_send(tone);
}

fn run(requests: &Receiver<Tone>) {
    while let Ok(first) = requests.recv() {
        let voice = Arc::new(Mutex::new(Voice::default()));
        let mut rate = 0;
        let stream = crate::audio_output::play(|device_rate| {
            rate = device_rate;
            let voice = voice.clone();
            move || voice.lock().unwrap_or_else(PoisonError::into_inner).next()
        });
        let mut request = Ok(first);
        // Without an output the requests are still taken, and it is only looked for again after
        // a pause.
        while let Ok(tone) = request {
            if stream.is_ok() {
                voice.lock().unwrap_or_else(PoisonError::into_inner).start(tone, rate);
            }
            request = requests.recv_timeout(IDLE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    #[test]
    fn every_sound_is_short_quiet_and_ends_in_silence() {
        for (tone, longest) in [(Tone::Move, 0.04), (Tone::Confirm, 0.13), (Tone::Back, 0.13)] {
            let samples = tone.samples(RATE);
            let seconds = samples.len() as f32 / RATE as f32;
            let peak = samples.iter().fold(0f32, |peak, value| peak.max(value.abs()));
            assert!(seconds <= longest, "{tone:?} lasts {seconds}");
            assert!((0.015..=0.05).contains(&peak), "{tone:?} reaches {peak}");
            assert!(samples[0].abs() < 0.001 && samples[samples.len() - 1].abs() < 0.001);
        }
    }

    #[test]
    fn moves_do_not_pile_up_but_a_confirmation_is_heard_at_once() {
        let mut voice = Voice::default();
        voice.start(Tone::Move, RATE);
        for _ in 0..100 {
            voice.next();
        }
        voice.start(Tone::Move, RATE);
        assert_eq!(voice.position, 100, "the first one is still playing");
        voice.start(Tone::Confirm, RATE);
        assert_eq!(voice.position, 0);
        assert_eq!(voice.samples, Tone::Confirm.samples(RATE));
        while voice.position < voice.samples.len() {
            voice.next();
        }
        voice.start(Tone::Move, RATE);
        assert_eq!(voice.position, 0);
    }
}
