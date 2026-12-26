//! Per-speaker audio ring-buffer mixing, gain control, and 48 kHz CPAL output stream.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc, Mutex, OnceLock,
    },
};

#[derive(Default)]
pub(super) struct Speaker {
    pub samples: VecDeque<i16>,
    pub playing: bool,
    pub gain: Option<Arc<AtomicU32>>,
}

pub(super) type Mixer = HashMap<String, Speaker>;

static USER_GAINS: OnceLock<Mutex<HashMap<String, Arc<AtomicU32>>>> = OnceLock::new();

pub fn user_gain(user: &str) -> Arc<AtomicU32> {
    let gains = USER_GAINS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut gains = gains.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    gains
        .entry(user.to_string())
        .or_insert_with(|| Arc::new(AtomicU32::new(100)))
        .clone()
}

pub fn set_user_volume(user: &str, volume: u32) -> Result<(), String> {
    if volume > 200 {
        return Err("Volume inválido.".into());
    }
    if !user.starts_with('@')
        || user.len() > 255
        || user.matches(':').count() != 1
        || user.chars().any(char::is_control)
    {
        return Err("Usuário inválido.".into());
    }
    user_gain(user).store(volume, Ordering::Release);
    Ok(())
}

const FRAME: usize = 480;
const PREBUFFER: usize = 4 * FRAME;
const MAX_BACKLOG: usize = 20 * FRAME;
const TRIMMED_BACKLOG: usize = 6 * FRAME;

pub(super) fn enqueue(speaker: &mut Speaker, samples: &[i16]) {
    speaker.samples.extend(samples);
    if speaker.samples.len() > MAX_BACKLOG {
        let excess = speaker.samples.len() - TRIMMED_BACKLOG;
        speaker.samples.drain(..excess);
    }
    if speaker.samples.len() >= PREBUFFER {
        speaker.playing = true;
    }
}

pub(super) fn frame_level(samples: &[i16]) -> f32 {
    let sum: f32 = samples.iter().map(|&x| (x as f32 / 32768.).powi(2)).sum();
    (sum / samples.len().max(1) as f32).sqrt()
}

pub(super) fn mix_sample(queues: &mut Mixer) -> f32 {
    let mut sum = 0i64;
    for speaker in queues.values_mut().filter(|s| s.playing) {
        match speaker.samples.pop_front() {
            Some(sample) => {
                sum += match &speaker.gain {
                    Some(gain) => i64::from(sample) * i64::from(gain.load(Ordering::Relaxed)) / 100,
                    None => i64::from(sample),
                }
            }
            None => speaker.playing = false,
        }
    }
    (sum as f32 / 32768.).clamp(-1., 1.)
}

fn output<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    queue: Arc<Mutex<Mixer>>,
    volume: Arc<AtomicU32>,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    let channels = config.channels as usize;
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                let mut locked = queue.lock().ok();
                let gain = volume.load(Ordering::Relaxed) as f32 / 100.;
                for frame in data.chunks_mut(channels) {
                    let value = locked
                        .as_mut()
                        .map(|queues| mix_sample(queues))
                        .unwrap_or(0.)
                        * gain;
                    let value = value.clamp(-1., 1.);
                    for sample in frame {
                        *sample = T::from_sample_(value);
                    }
                }
            },
            move |_| {
                failed.store(true, Ordering::Release);
            },
            None,
        )
        .map_err(|_| "Não foi possível abrir a saída de áudio.".into())
}

pub(super) fn playback(
    queue: Arc<Mutex<Mixer>>,
    volume: Arc<AtomicU32>,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream, String> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("Nenhuma saída de áudio padrão.")?;
    let cfg = device
        .supported_output_configs()
        .map_err(|_| "Saída de áudio indisponível.")?
        .find(|c| {
            c.channels() > 0
                && c.min_sample_rate().0 <= 48000
                && c.max_sample_rate().0 >= 48000
                && matches!(
                    c.sample_format(),
                    cpal::SampleFormat::F32 | cpal::SampleFormat::I16 | cpal::SampleFormat::U16
                )
        })
        .ok_or("A saída de áudio precisa oferecer 48 kHz neste sistema.")?
        .with_sample_rate(cpal::SampleRate(48000));
    let config = cfg.config();
    let stream = match cfg.sample_format() {
        cpal::SampleFormat::F32 => output::<f32>(&device, &config, queue, volume, failed),
        cpal::SampleFormat::I16 => output::<i16>(&device, &config, queue, volume, failed),
        cpal::SampleFormat::U16 => output::<u16>(&device, &config, queue, volume, failed),
        _ => unreachable!(),
    }?;
    stream
        .play()
        .map_err(|_| "Falha ao iniciar saída de áudio.")?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::super::user_of;
    use super::*;

    #[test]
    fn each_person_is_mixed_at_the_listener_volume() {
        let mut queues = Mixer::new();
        let (quiet, silent) = (Arc::new(AtomicU32::new(50)), Arc::new(AtomicU32::new(0)));
        queues.insert(
            "a".into(),
            Speaker {
                samples: VecDeque::from([10000]),
                playing: true,
                gain: Some(quiet),
            },
        );
        queues.insert(
            "b".into(),
            Speaker {
                samples: VecDeque::from([10000]),
                playing: true,
                gain: Some(silent),
            },
        );
        queues.insert(
            "share".into(),
            Speaker {
                samples: VecDeque::from([2000]),
                playing: true,
                gain: None,
            },
        );
        assert_eq!(mix_sample(&mut queues), 7000. / 32768.);
        assert_eq!(user_of("@ana:matrix.org:DEVICE"), "@ana:matrix.org");
        assert_eq!(user_of("@ana:matrix.org"), "@ana:matrix.org");
        assert!(Arc::ptr_eq(
            &user_gain("@test-volume:example.org"),
            &user_gain("@test-volume:example.org")
        ));
    }

    #[test]
    fn playback_backlog_is_bounded() {
        let mut speaker = Speaker::default();
        enqueue(&mut speaker, &vec![1; MAX_BACKLOG]);
        enqueue(&mut speaker, &[2; 480]);
        assert_eq!(speaker.samples.len(), TRIMMED_BACKLOG);
        assert_eq!(speaker.samples.back(), Some(&2));
    }

    #[test]
    fn playback_waits_for_prebuffer_after_running_dry() {
        let mut queues = Mixer::new();
        queues.insert("a".into(), Speaker::default());
        enqueue(queues.get_mut("a").unwrap(), &[1000; 480]);
        assert_eq!(mix_sample(&mut queues), 0.);
        enqueue(queues.get_mut("a").unwrap(), &[1000; PREBUFFER]);
        for _ in 0..PREBUFFER + 480 {
            assert!(mix_sample(&mut queues) > 0.);
        }
        assert_eq!(mix_sample(&mut queues), 0.);
        enqueue(queues.get_mut("a").unwrap(), &[1000; 480]);
        assert_eq!(mix_sample(&mut queues), 0.);
    }

    #[test]
    fn mixer_combines_speakers_without_overflow_or_stale_audio() {
        let mut queues = Mixer::new();
        let speaker = |samples: [i16; 2]| Speaker {
            samples: VecDeque::from(samples),
            playing: true,
            ..Speaker::default()
        };
        queues.insert("a".into(), speaker([30000, 100]));
        queues.insert("b".into(), speaker([30000, -100]));
        assert_eq!(mix_sample(&mut queues), 1.);
        assert_eq!(mix_sample(&mut queues), 0.);
        queues.remove("a");
        queues.remove("b");
        assert_eq!(mix_sample(&mut queues), 0.);
    }
}
