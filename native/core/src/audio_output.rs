//! The default sound output, for the short sounds the launcher generates itself.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// Starts playing what `source` gives for the sample rate of the device: one mono value for each
/// call, from -1 to 1. The sound stops when the stream is dropped.
pub(crate) fn play<S>(source: impl FnOnce(u32) -> S) -> Result<cpal::Stream, String>
where
    S: FnMut() -> f32 + Send + 'static,
{
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("Sem saída de áudio.")?;
    let supported = device
        .default_output_config()
        .map_err(|_| "Saída de áudio indisponível.")?;
    let config: cpal::StreamConfig = supported.config();
    let next = source(config.sample_rate.0);
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => open(&device, &config, next, |value| value),
        cpal::SampleFormat::I16 => {
            open(&device, &config, next, |value| (value * i16::MAX as f32) as i16)
        }
        cpal::SampleFormat::U16 => open(&device, &config, next, |value| {
            ((value + 1.) * 0.5 * u16::MAX as f32) as u16
        }),
        _ => return Err("Formato de áudio sem suporte.".into()),
    }
    .map_err(|_| "Não foi possível abrir a saída de áudio.")?;
    stream.play().map_err(|_| "Não foi possível tocar o som.")?;
    Ok(stream)
}

fn open<T: cpal::SizedSample + 'static>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut next: impl FnMut() -> f32 + Send + 'static,
    convert: fn(f32) -> T,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    let channels = config.channels as usize;
    device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            for frame in data.chunks_mut(channels) {
                frame.fill(convert(next()));
            }
        },
        |_| {},
        None,
    )
}
