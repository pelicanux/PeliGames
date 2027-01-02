//! Native LiveKit audio/video session lifecycle coordination for MatrixRTC voice channels.
//! Audio mixing lives in `mixer` and E2EE key management lives in `keys`.
mod keys;
mod mixer;
mod silence;

pub use self::keys::MediaKey;
pub use self::mixer::{set_user_volume, user_gain};

use self::keys::{apply_pending_keys, prepare_secure_media, valid_key, SecureMedia};
use self::mixer::{enqueue, frame_level, playback, Mixer, Speaker};
use self::silence::Silence;
use super::audio::route_new_streams;
use super::rtc::{
    clear_call_membership, credentials, current_identity, CallMembershipSession, RtcIdentity,
};
use super::screen::{
    feed, reset_stage, ScreenCommand, ScreenStatusEvent, ScreenStatusSink, Share, ShareQuality,
    PREVIEW,
};
use super::screen_audio::ShareAudio;
use super::voice::{
    capture, CallInput, MeterSink, MicSettings, NoiseMode, SPEAKING_HOLD, SPEAKING_LEVEL,
};
use livekit::e2ee::{E2eeOptions, EncryptionType};
use livekit::options::TrackPublishOptions;
use livekit::{
    prelude::*,
    webrtc::{
        audio_source::{native::NativeAudioSource, AudioSourceOptions, RtcAudioSource},
        audio_stream::native::NativeAudioStream,
    },
};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use tokio_stream::StreamExt;

pub fn user_of(identity: &str) -> &str {
    match identity.match_indices(':').nth(1) {
        Some((index, _)) => &identity[..index],
        None => identity,
    }
}

static PREPARATION: AtomicU64 = AtomicU64::new(0);
static JOIN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Clone, Debug)]
pub enum CallEvent {
    Status {
        call_id: String,
        state: CallConnectionState,
        participants: usize,
    },
    Speaking {
        call_id: String,
        identities: Vec<String>,
    },
    /// Who has the microphone off.
    Muted {
        call_id: String,
        identities: Vec<String>,
    },
    Screens {
        call_id: String,
        identities: Vec<String>,
    },
    ScreenStatus(ScreenStatusEvent),
    Ended {
        call_id: String,
        error: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallConnectionState {
    Connected,
    Reconnecting,
}

pub type CallEventSink = Arc<dyn Fn(CallEvent) + Send + Sync>;

struct Call {
    id: String,
    room_id: String,
    identity: RtcIdentity,
    keys: Option<std::sync::mpsc::SyncSender<MediaKey>>,
    stop: Arc<AtomicBool>,
    muted: Arc<AtomicBool>,
    volume: Arc<AtomicU32>,
    mic: Arc<MicSettings>,
    screen: tokio::sync::mpsc::UnboundedSender<ScreenCommand>,
    thread: std::thread::JoinHandle<()>,
}

static CALL: OnceLock<Mutex<Option<Call>>> = OnceLock::new();

fn state() -> &'static Mutex<Option<Call>> {
    CALL.get_or_init(|| Mutex::new(None))
}

fn emit_screens(
    sink: &CallEventSink,
    call_id: &str,
    screens: &HashMap<String, (String, RemoteTrackPublication)>,
) {
    let mut identities: Vec<String> = screens
        .values()
        .map(|(identity, _)| identity.clone())
        .collect();
    identities.sort();
    identities.dedup();
    sink(CallEvent::Screens {
        call_id: call_id.to_string(),
        identities,
    });
}

async fn cancelled(stop: &AtomicBool) {
    while !stop.load(Ordering::Acquire) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Connects to the server of the voice and publishes what `source` hears.
async fn link(
    url: &str,
    token: &str,
    options: RoomOptions,
    source: NativeAudioSource,
) -> Result<(Room, tokio::sync::mpsc::UnboundedReceiver<RoomEvent>), String> {
    let connecting = Room::connect(url, token, options);
    let (room, events) = tokio::time::timeout(Duration::from_secs(20), connecting)
        .await
        .map_err(|_| "O servidor de voz não respondeu.")?
        .map_err(|_| "Não foi possível conectar ao servidor de voz.")?;
    let track =
        LocalAudioTrack::create_audio_track("microphone", RtcAudioSource::Native(source));
    let local = room.local_participant();
    let options =
        TrackPublishOptions { source: TrackSource::Microphone, ..Default::default() };
    let publishing = local.publish_track(LocalTrack::Audio(track), options);
    if !matches!(tokio::time::timeout(Duration::from_secs(15), publishing).await, Ok(Ok(_))) {
        let _ = room.close().await;
        return Err("Falha ao publicar o microfone.".into());
    }
    Ok((room, events))
}

/// Takes back an entry in the room that may still be on its way.
async fn withdraw(entry: tokio::task::JoinHandle<Result<CallMembershipSession, String>>) {
    let wait = Duration::from_secs(4);
    if let Ok(Ok(Ok(mut session))) = tokio::time::timeout(wait, entry).await {
        let _ = tokio::time::timeout(wait, session.leave()).await;
    }
}

#[allow(clippy::too_many_arguments)]
fn run(
    on_event: CallEventSink,
    on_meter: Option<MeterSink>,
    mic_settings: Arc<MicSettings>,
    stop: Arc<AtomicBool>,
    muted: Arc<AtomicBool>,
    volume: Arc<AtomicU32>,
    room_id: String,
    rtc_identity: RtcIdentity,
    url: String,
    token: String,
    mut secure: Option<SecureMedia>,
    call_id: String,
    mut screen: tokio::sync::mpsc::UnboundedReceiver<ScreenCommand>,
) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|_| "Falha ao preparar chamada.")?;
    let _guard = runtime.enter();
    let queue = Arc::new(Mutex::new(Mixer::new()));
    let failed = Arc::new(AtomicBool::new(false));
    let _speaker = playback(queue.clone(), volume, failed.clone())?;
    let outcome = runtime.block_on(async {
        let mut options = RoomOptions::default();
        if let Some(secure) = &secure {
            options.encryption = Some(E2eeOptions {
                encryption_type: EncryptionType::Gcm,
                key_provider: secure.provider.clone(),
            });
        }
        // The microphone, the entry in the room and the server of the voice do not wait for each
        // other, which is what takes most of the time to enter.
        let source = NativeAudioSource::new(AudioSourceOptions::default(), 48000, 1, 0);
        let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel(1);
        let input = CallInput {
            source: source.clone(),
            muted: muted.clone(),
            mic: mic_settings.clone(),
        };
        let capture_stop = stop.clone();
        let mic = std::thread::spawn(move || {
            let mode = NoiseMode::from_code(input.mic.noise.load(Ordering::Acquire));
            capture(on_meter, mode, &capture_stop, ready_tx, input)
        });
        let mut entry = tokio::spawn(async move {
            CallMembershipSession::join(&room_id, &rtc_identity).await
        });
        let linked = tokio::select! {
            _ = cancelled(&stop) => None,
            result = link(&url, &token, options, source) => Some(result),
        };
        let entered = match &linked {
            Some(Ok(_)) => tokio::select! {
                _ = cancelled(&stop) => None,
                result = &mut entry => Some(result),
            },
            _ => None,
        };
        let (room, mut events, rtc_session) = match (linked, entered) {
            (Some(Ok((room, events))), Some(Ok(Ok(session)))) => {
                (room, events, Arc::new(tokio::sync::Mutex::new(session)))
            }
            (linked, entered) => {
                stop.store(true, Ordering::Release);
                let waiting = entered.is_none();
                let result = match (linked, entered) {
                    (Some(Err(error)), _) => Err(error),
                    (Some(Ok((room, _))), entered) => {
                        let _ = tokio::time::timeout(Duration::from_secs(3), room.close()).await;
                        match entered {
                            Some(Ok(Err(error))) => Err(error),
                            Some(Err(_)) => Err("Falha ao preparar chamada.".into()),
                            _ => Ok(()),
                        }
                    }
                    (None, _) => Ok(()),
                };
                if waiting {
                    withdraw(entry).await;
                }
                let _ = tokio::task::spawn_blocking(move || mic.join()).await;
                return result;
            }
        };
        let local_identity = room.local_participant().identity().to_string();
        route_new_streams();
        let mut silence = Silence::default();
        let loud: Arc<Mutex<HashMap<String, Instant>>> = Arc::default();
        let mut speaking_now: Vec<String> = Vec::new();
        let mut identities: HashMap<String, String> = HashMap::new();
        let ready =
            tokio::task::spawn_blocking(move || ready_rx.recv_timeout(Duration::from_secs(15)))
                .await;
        let mut outcome = Ok(());
        let mut share: Option<Share> = None;
        let mut screens: HashMap<String, (String, RemoteTrackPublication)> = HashMap::new();
        let mut screen_sounds: HashMap<String, (String, RemoteTrackPublication)> = HashMap::new();
        let hear = |sounds: &HashMap<String, (String, RemoteTrackPublication)>,
                    who: &Option<String>,
                    on: bool| {
            for (identity, publication) in sounds.values() {
                if Some(identity) == who.as_ref() {
                    publication.set_subscribed(on);
                }
            }
        };
        let (mut watched, mut viewer): (Option<String>, Option<(String, tokio::task::JoinHandle<()>)>) =
            (None, None);
        for participant in room.remote_participants().values() {
            for (sid, publication) in participant.track_publications() {
                if publication.source() == TrackSource::ScreenshareAudio {
                    screen_sounds.insert(
                        sid.to_string(),
                        (participant.identity().to_string(), publication),
                    );
                } else if publication.source() == TrackSource::Screenshare {
                    screens.insert(
                        sid.to_string(),
                        (participant.identity().to_string(), publication),
                    );
                }
            }
        }
        let mut remote_tasks: HashMap<String, tokio::task::JoinHandle<()>> = HashMap::new();
        if !matches!(ready, Ok(Ok(Ok(())))) {
            outcome = Err("Não foi possível iniciar o microfone da chamada.".into());
        } else {
            on_event(CallEvent::Status {
                call_id: call_id.clone(),
                state: CallConnectionState::Connected,
                participants: room.remote_participants().len() + 1,
            });
            emit_screens(&on_event, &call_id, &screens);
            let mut tick = tokio::time::interval(Duration::from_millis(100));
            let mut heartbeat = tokio::time::interval(CallMembershipSession::refresh_interval());
            let mut delay_restart =
                tokio::time::interval(CallMembershipSession::delay_restart_interval());
            heartbeat.tick().await;
            delay_restart.tick().await;
            let screen_sink: ScreenStatusSink = {
                let sink = on_event.clone();
                Arc::new(move |ev| sink(CallEvent::ScreenStatus(ev)))
            };
            loop {
                tokio::select! {
                    _ = delay_restart.tick() => {
                        let sess = rtc_session.clone();
                        tokio::spawn(async move {
                            sess.lock().await.restart_delayed_leave().await;
                        });
                    }
                    _ = heartbeat.tick() => {
                        let sess = rtc_session.clone();
                        tokio::spawn(async move {
                            let _ = sess.lock().await.refresh().await;
                        });
                    }
                    _ = tick.tick() => {
                        if stop.load(Ordering::Acquire) { break; }
                        if let Some(secure) = &mut secure {
                            apply_pending_keys(secure, &room);
                        }
                        if failed.load(Ordering::Acquire) || mic.is_finished() {
                            outcome = Err("Dispositivo de áudio interrompido. A chamada foi encerrada.".into());
                            break;
                        }
                        silence.tell(&room, muted.load(Ordering::Acquire));
                        if let Some(identities) = silence.news(&room) {
                            on_event(CallEvent::Muted { call_id: call_id.clone(), identities });
                        }
                        let mut speaking: Vec<String> = loud
                            .lock()
                            .map(|loud| {
                                loud.iter()
                                    .filter(|(_, at)| at.elapsed() < SPEAKING_HOLD)
                                    .map(|(identity, _)| identity.clone())
                                    .collect()
                            })
                            .unwrap_or_default();
                        if mic_settings.speaking.load(Ordering::Acquire) {
                            speaking.push(local_identity.clone());
                        }
                        speaking.sort();
                        if speaking != speaking_now {
                            on_event(CallEvent::Speaking {
                                call_id: call_id.clone(),
                                identities: speaking.clone(),
                            });
                            speaking_now = speaking;
                        }
                    }
                    Some(command) = screen.recv() => match command {
                        ScreenCommand::Share(Some((audio, quality))) => {
                            if share.as_ref().is_none_or(|s| s.finished()) {
                                share = Some(Share::start(
                                    screen_sink.clone(),
                                    room.local_participant(),
                                    Some(call_id.clone()),
                                    audio,
                                    quality,
                                ));
                            }
                        }
                        ScreenCommand::Share(None) => {
                            if let Some(s) = share.take() {
                                s.stop().await;
                            }
                        }
                        ScreenCommand::Watch(target) => {
                            if let Some((sid, task)) = viewer.take() {
                                task.abort();
                                if let Some((_, publication)) = screens.get(&sid) {
                                    publication.set_subscribed(false);
                                }
                            }
                            PREVIEW.store(false, Ordering::Release);
                            reset_stage();
                            hear(&screen_sounds, &watched, false);
                            watched = target.clone();
                            hear(&screen_sounds, &watched, true);
                            if target.as_deref() == Some("local") {
                                PREVIEW.store(true, Ordering::Release);
                            } else if let Some((sid, (_, publication))) =
                                screens.iter().find(|(_, (identity, _))| Some(identity) == target.as_ref())
                            {
                                match publication.track() {
                                    Some(RemoteTrack::Video(video)) => {
                                        viewer = Some((sid.clone(), feed(video)));
                                    }
                                    _ => publication.set_subscribed(true),
                                }
                            }
                        }
                    },
                    event = events.recv() => match event {
                        Some(RoomEvent::TrackSubscribed {
                            track: RemoteTrack::Audio(audio),
                            publication,
                            participant,
                        }) => {
                            let sid = publication.sid().to_string();
                            if remote_tasks.contains_key(&sid) { continue; }
                            let identity = participant.identity().to_string();
                            let screen_sound = publication.source() == TrackSource::ScreenshareAudio;
                            if screen_sound && watched.as_ref() != Some(&identity) {
                                publication.set_subscribed(false);
                                continue;
                            }
                            identities.insert(sid.clone(), identity.clone());
                            let loud = loud.clone();
                            let mut stream = NativeAudioStream::new(audio.rtc_track(), 48000, 1);
                            let queue = queue.clone();
                            let track_id = sid.clone();
                            let gain = (!screen_sound).then(|| user_gain(user_of(&identity)));
                            if let Ok(mut q) = queue.lock() {
                                q.insert(sid.clone(), Speaker { gain, ..Speaker::default() });
                            }
                            remote_tasks.insert(
                                sid,
                                tokio::spawn(async move {
                                    while let Some(frame) = stream.next().await {
                                        if !screen_sound && frame_level(&frame.data) > SPEAKING_LEVEL {
                                            if let Ok(mut loud) = loud.lock() {
                                                loud.insert(identity.clone(), Instant::now());
                                            }
                                        }
                                        if let Ok(mut queues) = queue.lock() {
                                            if let Some(q) = queues.get_mut(&track_id) {
                                                enqueue(q, &frame.data);
                                            }
                                        }
                                    }
                                    if let Ok(mut q) = queue.lock() {
                                        q.remove(&track_id);
                                    }
                                }),
                            );
                        }
                        Some(RoomEvent::TrackSubscribed {
                            track: RemoteTrack::Video(video),
                            publication,
                            participant,
                        }) => {
                            let (sid, identity) =
                                (publication.sid().to_string(), participant.identity().to_string());
                            if publication.source() == TrackSource::Screenshare
                                && watched.as_ref() == Some(&identity)
                            {
                                if viewer.as_ref().is_none_or(|(s, _)| *s != sid) {
                                    if let Some((_, old)) = viewer.take() {
                                        old.abort();
                                    }
                                    viewer = Some((sid, feed(video)));
                                }
                            } else {
                                publication.set_subscribed(false);
                            }
                        }
                        Some(RoomEvent::TrackUnsubscribed {
                            track: RemoteTrack::Video(_),
                            publication,
                            ..
                        }) => {
                            let sid = publication.sid().to_string();
                            if viewer.as_ref().is_some_and(|(s, _)| *s == sid) {
                                if let Some((_, task)) = viewer.take() {
                                    task.abort();
                                }
                                reset_stage();
                            }
                        }
                        Some(RoomEvent::TrackPublished { publication, participant }) => {
                            if publication.source() == TrackSource::ScreenshareAudio {
                                screen_sounds.insert(
                                    publication.sid().to_string(),
                                    (participant.identity().to_string(), publication),
                                );
                                continue;
                            }
                            if publication.source() == TrackSource::Screenshare {
                                screens.insert(
                                    publication.sid().to_string(),
                                    (participant.identity().to_string(), publication),
                                );
                                emit_screens(&on_event, &call_id, &screens);
                            }
                        }
                        Some(RoomEvent::TrackUnpublished { publication, .. }) => {
                            let sid = publication.sid().to_string();
                            screen_sounds.remove(&sid);
                            if screens.remove(&sid).is_some() {
                                if viewer.as_ref().is_some_and(|(s, _)| *s == sid) {
                                    if let Some((_, task)) = viewer.take() {
                                        task.abort();
                                    }
                                    reset_stage();
                                }
                                emit_screens(&on_event, &call_id, &screens);
                            }
                        }
                        Some(RoomEvent::TrackUnsubscribed {
                            track: RemoteTrack::Audio(_),
                            publication,
                            ..
                        }) => {
                            let sid = publication.sid().to_string();
                            if let Some(task) = remote_tasks.remove(&sid) {
                                task.abort();
                            }
                            if let Some(identity) = identities.remove(&sid) {
                                if let Ok(mut loud) = loud.lock() {
                                    loud.remove(&identity);
                                }
                            }
                            if let Ok(mut q) = queue.lock() {
                                q.remove(&sid);
                            }
                        }
                        Some(RoomEvent::Reconnecting) => {
                            silence.forget();
                            on_event(CallEvent::Status {
                                call_id: call_id.clone(),
                                state: CallConnectionState::Reconnecting,
                                participants: room.remote_participants().len() + 1,
                            });
                        }
                        Some(RoomEvent::Reconnected)
                        | Some(RoomEvent::ParticipantConnected(_))
                        | Some(RoomEvent::ParticipantDisconnected(_)) => {
                            on_event(CallEvent::Status {
                                call_id: call_id.clone(),
                                state: CallConnectionState::Connected,
                                participants: room.remote_participants().len() + 1,
                            });
                        }
                        Some(RoomEvent::Disconnected { .. }) | None => {
                            outcome = Err("A conexão com o servidor foi encerrada.".into());
                            break;
                        }
                        _ => {}
                    },
                }
            }
        }
        if let Some(s) = share.take() {
            s.stop().await;
        }
        if let Some((_, task)) = viewer.take() {
            task.abort();
        }
        PREVIEW.store(false, Ordering::Release);
        reset_stage();
        stop.store(true, Ordering::Release);
        let _ = tokio::task::spawn_blocking(move || mic.join()).await;
        for (_, task) in remote_tasks {
            task.abort();
        }
        let _ = tokio::time::timeout(Duration::from_secs(3), async {
            let mut sess = rtc_session.lock().await;
            let _ = sess.leave().await;
        })
        .await;
        let _ = tokio::time::timeout(Duration::from_secs(3), room.close()).await;
        outcome
    });
    outcome
}

pub fn stop_call_blocking() {
    PREPARATION.fetch_add(1, Ordering::AcqRel);
    let call = state()
        .lock()
        .ok()
        .and_then(|mut current| current.take());
    if let Some(call) = call {
        call.stop.store(true, Ordering::Release);
        let room_id = call.room_id;
        let id = call.identity;
        if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            rt.block_on(async move {
                let _ = tokio::time::timeout(
                    Duration::from_secs(2),
                    clear_call_membership(&room_id, &id),
                )
                .await;
            });
        }
        let _ = call.thread.join();
    }
}

pub async fn stop_call() {
    tokio::task::spawn_blocking(stop_call_blocking).await.ok();
}

pub fn set_screen_share(
    on: bool,
    audio: Option<ShareAudio>,
    quality: Option<ShareQuality>,
) -> Result<(), String> {
    let current = state().lock().map_err(|_| "Estado indisponível.")?;
    let call = current
        .as_ref()
        .filter(|c| !c.thread.is_finished())
        .ok_or("Nenhuma chamada ativa.")?;
    call.screen
        .send(ScreenCommand::Share(
            on.then(|| (audio.unwrap_or_default(), quality.unwrap_or_default().checked())),
        ))
        .map_err(|_| "A chamada está sendo encerrada.".to_string())
}

pub fn watch_screen(identity: Option<String>) -> Result<(), String> {
    if identity
        .as_ref()
        .is_some_and(|id| id.is_empty() || id.len() > 512)
    {
        return Err("Transmissão inválida.".into());
    }
    let current = state().lock().map_err(|_| "Estado indisponível.")?;
    let call = current
        .as_ref()
        .filter(|c| !c.thread.is_finished())
        .ok_or("Nenhuma chamada ativa.")?;
    call.screen
        .send(ScreenCommand::Watch(identity))
        .map_err(|_| "A chamada está sendo encerrada.".to_string())
}

pub fn update_controls(
    muted: bool,
    volume: u32,
    noise: Option<NoiseMode>,
    mic_volume: Option<u32>,
    agc: Option<bool>,
) -> Result<(), String> {
    if volume > 200 {
        return Err("Volume inválido.".into());
    }
    if mic_volume.is_some_and(|v| v > 200) {
        return Err("Volume do microfone inválido.".into());
    }
    let current = state().lock().map_err(|_| "Estado indisponível.")?;
    let call = current.as_ref().ok_or("Nenhuma chamada ativa.")?;
    call.muted.store(muted, Ordering::Release);
    call.volume.store(volume, Ordering::Release);
    if let Some(mode) = noise {
        call.mic.noise.store(mode.code(), Ordering::Release);
    }
    if let Some(percent) = mic_volume {
        call.mic.gain.store(percent, Ordering::Release);
    }
    if let Some(enabled) = agc {
        call.mic.agc.store(enabled, Ordering::Release);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn start_room_call(
    room: String,
    mode: NoiseMode,
    muted_initial: bool,
    volume_initial: u32,
    mic_volume_initial: u32,
    agc_initial: bool,
    keys: Vec<MediaKey>,
    call_id: String,
    encrypted: bool,
    on_event: CallEventSink,
    on_meter: Option<MeterSink>,
) -> Result<String, String> {
    if call_id.len() > 64
        || call_id.is_empty()
        || keys.len() > 512
        || keys.iter().any(|k| !valid_key(k))
        || (!encrypted && !keys.is_empty())
    {
        return Err("Parâmetros de chamada inválidos.".into());
    }
    let _join = JOIN
        .try_lock()
        .map_err(|_| "Uma chamada já está sendo preparada.")?;
    let attempt = PREPARATION.load(Ordering::Acquire);
    let authorization = async {
        let rtc_id = current_identity().await?;
        let local_identity = rtc_id.call_identity();
        let own = if encrypted {
            Some(
                keys.iter()
                    .rev()
                    .find(|k| k.identity == local_identity)
                    .ok_or("A chave de voz desta sala criptografada não está disponível.")?
                    .clone(),
            )
        } else {
            None
        };
        let (url, token) = credentials(&room).await?;
        Ok::<_, String>((rtc_id, own, url, token))
    };
    let cancellation = async {
        while attempt == PREPARATION.load(Ordering::Acquire) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let (rtc_id, own, url, token) = tokio::select! {
        _ = cancellation => return Err("Conexão cancelada.".into()),
        result = authorization => result?,
    };
    if attempt != PREPARATION.load(Ordering::Acquire) {
        return Err("Conexão cancelada.".into());
    }
    let mut current = state().lock().map_err(|_| "Estado indisponível.")?;
    if current.as_ref().is_some_and(|c| !c.thread.is_finished()) {
        return Err("Saia da chamada atual antes de entrar em outra sala.".into());
    }
    if let Some(old) = current.take() {
        let _ = old.thread.join();
    }
    let (key_tx, secure) = prepare_secure_media(own, keys);
    let stop = Arc::new(AtomicBool::new(false));
    let muted = Arc::new(AtomicBool::new(muted_initial));
    let volume = Arc::new(AtomicU32::new(volume_initial.min(200)));
    let mic = Arc::new(MicSettings::new(mode, mic_volume_initial, agc_initial));
    let (s, m, v, n) = (stop.clone(), muted.clone(), volume.clone(), mic.clone());
    let local_call_id = call_id.clone();
    let local_identity = rtc_id.call_identity();
    let (screen, screen_rx) = tokio::sync::mpsc::unbounded_channel();
    let call_room = room.clone();
    let call_rtc_id = rtc_id.clone();
    let thread = std::thread::spawn(move || {
        let sink = on_event.clone();
        let cid = call_id.clone();
        let result = run(
            sink,
            on_meter,
            n,
            s,
            m,
            v,
            call_room,
            call_rtc_id,
            url,
            token,
            secure,
            cid.clone(),
            screen_rx,
        );
        on_event(CallEvent::Ended {
            call_id: cid,
            error: result.err(),
        });
    });
    *current = Some(Call {
        id: local_call_id,
        room_id: room,
        identity: rtc_id,
        keys: key_tx,
        stop,
        muted,
        volume,
        mic,
        screen,
        thread,
    });
    Ok(local_identity)
}

pub fn push_media_key(call_id: &str, key: MediaKey) -> Result<(), String> {
    if !valid_key(&key) {
        return Err("Chave de voz inválida.".into());
    }
    let current = state().lock().map_err(|_| "Estado indisponível.")?;
    let call = current
        .as_ref()
        .filter(|c| c.id == call_id)
        .ok_or("Chamada encerrada.")?;
    call.keys
        .as_ref()
        .ok_or("Chamada sem criptografia.")?
        .try_send(key)
        .map_err(|_| "Não foi possível atualizar a chave de voz.".into())
}
