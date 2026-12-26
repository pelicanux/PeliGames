//! Screen sharing in a native MatrixRTC call: WebRTC desktop capture (PipeWire/X11)
//! encoded as H.264 with optional simulcast, and decoded remote/preview frames
//! exposed as GPUI-ready BGRA byte buffers via `StageSlot`.
use super::screen_audio::{self, ShareAudio};
use livekit::options::{
    AudioEncoding, DegradationPreference, TrackPublishOptions, VideoCodec, VideoEncoderBackend,
    VideoEncoding, VideoPreset,
};
use livekit::prelude::*;
use livekit::webrtc::{
    audio_source::{native::NativeAudioSource, AudioSourceOptions, RtcAudioSource},
    desktop_capturer::{
        CaptureError, DesktopCaptureSourceType, DesktopCapturer, DesktopCapturerOptions,
        DesktopFrame,
    },
    native::yuv_helper,
    prelude::{I420Buffer, VideoBuffer, VideoFrame, VideoRotation},
    video_source::{native::NativeVideoSource, RtcVideoSource, VideoResolution},
    video_stream::native::NativeVideoStream,
};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use tokio_stream::StreamExt;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ShareQuality {
    pub height: u32,
    pub fps: u32,
    pub auto: bool,
}

impl Default for ShareQuality {
    fn default() -> Self {
        Self {
            height: 1080,
            fps: 30,
            auto: false,
        }
    }
}

impl ShareQuality {
    pub fn checked(self) -> Self {
        if self.auto {
            Self {
                height: 1080,
                fps: 30,
                auto: true,
            }
        } else if matches!(self.height, 720 | 1080) && matches!(self.fps, 30 | 60) {
            self
        } else {
            Self::default()
        }
    }

    pub fn size(self) -> (i32, i32) {
        if self.height == 720 {
            (1280, 720)
        } else {
            (1920, 1080)
        }
    }

    pub fn interval(self) -> Duration {
        Duration::from_micros(1_000_000 / self.fps as u64)
    }

    pub fn bitrate(self) -> u64 {
        match (self.height, self.fps) {
            (720, 30) => 2_000_000,
            (720, _) | (_, 30) => 3_500_000,
            _ => 6_000_000,
        }
    }
}

const AUDIO_BITRATE: u64 = 128_000;
const CHOICE_TIMEOUT: Duration = Duration::from_secs(180);

/// Largest even size fitting inside `max_width x max_height` while preserving aspect ratio.
pub fn fit(width: i32, height: i32, max_width: i32, max_height: i32) -> (i32, i32) {
    let scale = (max_width as f64 / width as f64)
        .min(max_height as f64 / height as f64)
        .min(1.0);
    let even = |value: f64| ((value as i32) & !1).max(2);
    (even(width as f64 * scale), even(height as f64 * scale))
}

fn convert(frame: &DesktopFrame, (max_width, max_height): (i32, i32)) -> Option<I420Buffer> {
    let (width, height) = (frame.width() & !1, frame.height() & !1);
    if width < 2 || height < 2 || frame.stride() < width as u32 * 4 {
        return None;
    }
    let mut buffer = I420Buffer::new(width as u32, height as u32);
    let (stride_y, stride_u, stride_v) = buffer.strides();
    let (y, u, v) = buffer.data_mut();
    yuv_helper::argb_to_i420(
        frame.data(),
        frame.stride(),
        y,
        stride_y,
        u,
        stride_u,
        v,
        stride_v,
        width,
        height,
    );
    let (fit_width, fit_height) = fit(width, height, max_width, max_height);
    Some(if (fit_width, fit_height) == (width, height) {
        buffer
    } else {
        buffer.scale(fit_width, fit_height)
    })
}

fn capturer() -> Option<DesktopCapturer> {
    [
        DesktopCaptureSourceType::Generic,
        DesktopCaptureSourceType::Screen,
    ]
    .into_iter()
    .find_map(|kind| {
        let mut options = DesktopCapturerOptions::new(kind);
        options.set_include_cursor(true);
        DesktopCapturer::new(options)
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenStatusEvent {
    pub state: ScreenShareState,
    pub call_id: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenShareState {
    Choosing,
    Live,
    Off,
}

pub type ScreenStatusSink = Arc<dyn Fn(ScreenStatusEvent) + Send + Sync>;

/// One decoded frame in GPUI `RenderImage` BGRA format (`[B, G, R, A]` little-endian).
#[derive(Clone)]
pub struct StageFrame {
    pub generation: u64,
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// Shared video stage holder consumed by GPUI screens/docks without GTK overlay holes.
#[derive(Default)]
pub struct StageSlot {
    frame: Mutex<Option<StageFrame>>,
    generation: AtomicU64,
    target: AtomicU64,
    clear: AtomicBool,
}

static STAGE: OnceLock<Arc<StageSlot>> = OnceLock::new();

pub fn stage() -> &'static Arc<StageSlot> {
    STAGE.get_or_init(|| Arc::new(StageSlot::default()))
}

pub static PREVIEW: AtomicBool = AtomicBool::new(false);

impl StageSlot {
    /// Sets the desired maximum stage dimensions in device pixels (`0, 0` disables conversion).
    pub fn set_target_size(&self, width: u32, height: u32) {
        if width < 2 || height < 2 {
            self.target.store(0, Ordering::Release);
        } else {
            let packed = ((width.min(4096) as u64) << 32) | (height.min(4096) as u64);
            self.target.store(packed, Ordering::Release);
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    pub fn show(&self, buffer: &dyn VideoBuffer) {
        let target = self.target.load(Ordering::Acquire);
        let (max_w, max_h) = ((target >> 32) as i32, (target & 0xffff_ffff) as i32);
        if max_w < 2 || max_h < 2 {
            return;
        }
        if let Some((width, height, bgra)) = decode_bgra(buffer, max_w, max_h) {
            self.push_bgra(width as u32, height as u32, bgra);
        }
    }

    /// Publishes an already-scaled BGRA frame directly into the shared stage slot.
    pub fn push_bgra(&self, width: u32, height: u32, bgra: Vec<u8>) {
        if width == 0 || height == 0 || bgra.len() != (width as usize * height as usize * 4) {
            return;
        }
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        self.clear.store(false, Ordering::Release);
        if let Ok(mut slot) = self.frame.lock() {
            *slot = Some(StageFrame {
                generation,
                width,
                height,
                bgra,
            });
        }
    }

    pub fn reset(&self) {
        if let Ok(mut slot) = self.frame.lock() {
            *slot = None;
        }
        self.clear.store(true, Ordering::Release);
        self.generation.fetch_add(1, Ordering::AcqRel);
    }

    /// Returns `(cleared, Some(frame))` when `generation` changed since `last_seen_generation`.
    pub fn take_if_newer(&self, last_seen: u64) -> (bool, Option<StageFrame>) {
        let current = self.generation.load(Ordering::Acquire);
        if current == last_seen {
            return (false, None);
        }
        let cleared = self.clear.load(Ordering::Acquire);
        let frame = self
            .frame
            .lock()
            .ok()
            .and_then(|mut slot| slot.take());
        (cleared && frame.is_none(), frame)
    }
}

pub fn reset_stage() {
    stage().reset();
}

fn decode_bgra(buffer: &dyn VideoBuffer, max_width: i32, max_height: i32) -> Option<(i32, i32, Vec<u8>)> {
    let (width, height) = (buffer.width() as i32, buffer.height() as i32);
    if width < 2 || height < 2 {
        return None;
    }
    let (fit_width, fit_height) = fit(width, height, max_width, max_height);
    let mut i420 = buffer.to_i420();
    if (fit_width, fit_height) != (width, height) {
        i420 = i420.scale(fit_width, fit_height);
    }
    let (stride_y, stride_u, stride_v) = i420.strides();
    let (y, u, v) = i420.data();
    let stride = fit_width as u32 * 4;
    let mut pixels = vec![0; stride as usize * fit_height as usize];
    yuv_helper::i420_to_argb(
        y, stride_y, u, stride_u, v, stride_v, &mut pixels, stride, fit_width, fit_height,
    );
    Some((fit_width, fit_height, pixels))
}

fn capture(
    source: NativeVideoSource,
    stop: &AtomicBool,
    ready: mpsc::SyncSender<()>,
    quality: ShareQuality,
) -> Result<(), String> {
    let mut capturer = capturer().ok_or("Captura de tela indisponível neste sistema.")?;
    let failed = Arc::new(AtomicBool::new(false));
    let lost = failed.clone();
    let mut ready = Some(ready);
    let mut count = 0u32;
    capturer.start_capture(None, move |result| match result {
        Ok(frame) => {
            if let Some(buffer) = convert(&frame, quality.size()) {
                let frame = VideoFrame {
                    rotation: VideoRotation::VideoRotation0,
                    timestamp_us: 0,
                    frame_metadata: None,
                    buffer,
                };
                source.capture_frame(&frame);
                if let Some(ready) = ready.take() {
                    let _ = ready.send(());
                }
                count = count.wrapping_add(1);
                if PREVIEW.load(Ordering::Acquire) && count % (quality.fps / 15).max(1) == 0 {
                    stage().show(&frame.buffer);
                }
            }
        }
        Err(CaptureError::Permanent) => lost.store(true, Ordering::Release),
        Err(CaptureError::Temporary) => {}
    });
    let mut next = Instant::now();
    while !stop.load(Ordering::Acquire) {
        capturer.capture_frame();
        if failed.load(Ordering::Acquire) {
            return Err("O compartilhamento foi cancelado ou a tela deixou de existir.".into());
        }
        next += quality.interval();
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            next = now;
        }
    }
    Ok(())
}

async fn share(
    on_status: &ScreenStatusSink,
    participant: LocalParticipant,
    stop: &Arc<AtomicBool>,
    call_id: &Option<String>,
    audio: ShareAudio,
    quality: ShareQuality,
) -> Result<(), String> {
    let (width, height) = quality.size();
    let source = NativeVideoSource::new(
        VideoResolution {
            width: width as u32,
            height: height as u32,
        },
        true,
    );
    let (ready_tx, ready_rx) = mpsc::sync_channel(1);
    let thread = {
        let (source, stop) = (source.clone(), stop.clone());
        std::thread::spawn(move || capture(source, &stop, ready_tx, quality))
    };
    let finish = |thread: std::thread::JoinHandle<Result<(), String>>| async move {
        tokio::task::spawn_blocking(move || thread.join())
            .await
            .ok()
            .and_then(|joined| joined.ok())
            .unwrap_or(Ok(()))
    };
    on_status(ScreenStatusEvent {
        state: ScreenShareState::Choosing,
        call_id: call_id.clone(),
        error: None,
    });
    let started = Instant::now();
    loop {
        if ready_rx.try_recv().is_ok() {
            break;
        }
        if stop.load(Ordering::Acquire) || thread.is_finished() {
            stop.store(true, Ordering::Release);
            return finish(thread).await;
        }
        if started.elapsed() > CHOICE_TIMEOUT {
            stop.store(true, Ordering::Release);
            finish(thread).await?;
            return Err("Nenhuma tela foi escolhida.".into());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let track = LocalVideoTrack::create_video_track("screen", RtcVideoSource::Native(source));
    let options = TrackPublishOptions {
        source: TrackSource::Screenshare,
        video_codec: VideoCodec::H264,
        video_encoder: VideoEncoderBackend::Hardware,
        video_encoding: Some(VideoEncoding {
            max_bitrate: quality.bitrate(),
            max_framerate: quality.fps as f64,
        }),
        simulcast: quality.auto,
        simulcast_layers: quality.auto.then(|| {
            vec![
                VideoPreset::new(640, 360, 600_000, 15.0),
                VideoPreset::new(1280, 720, 1_500_000, 30.0),
            ]
        }),
        degradation_preference: quality.auto.then_some(DegradationPreference::Balanced),
        ..Default::default()
    };
    let publication = tokio::time::timeout(
        Duration::from_secs(15),
        participant.publish_track(LocalTrack::Video(track), options),
    )
    .await;
    let Ok(Ok(publication)) = publication else {
        stop.store(true, Ordering::Release);
        finish(thread).await?;
        return Err("Falha ao publicar a transmissão de tela.".into());
    };
    let mut warning: Option<String> = None;
    let mut sound = None;
    if audio != ShareAudio::None && !screen_audio::available() {
        warning = Some(screen_audio::MISSING.to_string());
    } else if audio != ShareAudio::None {
        let source = NativeAudioSource::new(AudioSourceOptions::default(), 48000, 2, 0);
        let track =
            LocalAudioTrack::create_audio_track("screen_audio", RtcAudioSource::Native(source.clone()));
        let options = TrackPublishOptions {
            source: TrackSource::ScreenshareAudio,
            audio_encoding: Some(AudioEncoding {
                max_bitrate: AUDIO_BITRATE,
            }),
            dtx: false,
            red: false,
            ..Default::default()
        };
        match tokio::time::timeout(
            Duration::from_secs(15),
            participant.publish_track(LocalTrack::Audio(track), options),
        )
        .await
        {
            Ok(Ok(publication)) => {
                let stop = stop.clone();
                let thread =
                    std::thread::spawn(move || screen_audio::capture(audio, source, stop));
                sound = Some((publication, thread));
            }
            _ => warning = Some("A transmissão segue sem som: falha ao publicar o áudio.".into()),
        }
    }
    on_status(ScreenStatusEvent {
        state: ScreenShareState::Live,
        call_id: call_id.clone(),
        error: warning,
    });
    while !stop.load(Ordering::Acquire) && !thread.is_finished() {
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    stop.store(true, Ordering::Release);
    let mut sids = vec![publication.sid()];
    if let Some((publication, thread)) = sound {
        sids.push(publication.sid());
        let _ = tokio::task::spawn_blocking(move || thread.join()).await;
    }
    for sid in sids {
        let _ = tokio::time::timeout(Duration::from_secs(5), participant.unpublish_track(&sid)).await;
    }
    finish(thread).await
}

pub struct Share {
    stop: Arc<AtomicBool>,
    task: tokio::task::JoinHandle<()>,
}

impl Share {
    pub fn start(
        on_status: ScreenStatusSink,
        participant: LocalParticipant,
        call_id: Option<String>,
        audio: ShareAudio,
        quality: ShareQuality,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let task = tokio::spawn(async move {
            let result =
                share(&on_status, participant, &flag, &call_id, audio, quality.checked()).await;
            on_status(ScreenStatusEvent {
                state: ScreenShareState::Off,
                call_id,
                error: result.err(),
            });
        });
        Self { stop, task }
    }

    pub fn finished(&self) -> bool {
        self.task.is_finished()
    }

    pub async fn stop(self) {
        self.stop.store(true, Ordering::Release);
        let _ = tokio::time::timeout(Duration::from_secs(8), self.task).await;
    }
}

pub enum ScreenCommand {
    Share(Option<(ShareAudio, ShareQuality)>),
    Watch(Option<String>),
}

/// Feeds a remote screen share video track into the shared stage buffer.
pub fn feed(track: RemoteVideoTrack) -> tokio::task::JoinHandle<()> {
    reset_stage();
    tokio::spawn(async move {
        let mut stream = NativeVideoStream::new(track.rtc_track());
        while let Some(frame) = stream.next().await {
            stage().show(frame.buffer.as_ref());
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{fit, ShareQuality, StageSlot};

    #[test]
    fn quality_choices_and_fallback() {
        let q = |height, fps| ShareQuality {
            height,
            fps,
            auto: false,
        };
        assert_eq!((q(720, 30).size(), q(720, 30).bitrate()), ((1280, 720), 2_000_000));
        assert_eq!(q(720, 60).bitrate(), 3_500_000);
        assert_eq!(q(1080, 30).bitrate(), 3_500_000);
        assert_eq!(
            (q(1080, 60).size(), q(1080, 60).bitrate()),
            ((1920, 1080), 6_000_000)
        );
        assert_eq!(q(1080, 60).interval().as_micros(), 16_666);
        assert_eq!(q(2160, 144).checked(), ShareQuality::default());
        assert_eq!(q(720, 60).checked(), q(720, 60));
        let auto = ShareQuality {
            height: 720,
            fps: 60,
            auto: true,
        }
        .checked();
        assert_eq!((auto.size(), auto.fps, auto.bitrate()), ((1920, 1080), 30, 3_500_000));
    }

    #[test]
    fn fit_keeps_aspect_and_even_sizes() {
        assert_eq!(fit(1920, 1080, 1920, 1080), (1920, 1080));
        assert_eq!(fit(3840, 2160, 1920, 1080), (1920, 1080));
        assert_eq!(fit(2560, 1440, 1920, 1080), (1920, 1080));
        assert_eq!(fit(3440, 1440, 1920, 1080), (1920, 802));
        assert_eq!(fit(1280, 720, 1920, 1080), (1280, 720));
        assert_eq!(fit(1001, 3, 1920, 1080), (1000, 2));
    }

    #[test]
    fn stage_slot_tracks_generation_and_resets() {
        let slot = StageSlot::default();
        assert_eq!(slot.generation(), 0);
        assert_eq!(slot.take_if_newer(0).1.is_none(), true);
        slot.set_target_size(1280, 720);
        let i420 = livekit::webrtc::prelude::I420Buffer::new(4, 4);
        slot.show(&i420);
        let g1 = slot.generation();
        assert!(g1 > 0);
        let (cleared, frame) = slot.take_if_newer(0);
        assert!(!cleared);
        let frame = frame.expect("decoded BGRA frame");
        assert_eq!((frame.width, frame.height, frame.bgra.len()), (4, 4, 64));
        slot.reset();
        let (cleared2, frame2) = slot.take_if_newer(g1);
        assert!(cleared2);
        assert!(frame2.is_none());
    }
}
