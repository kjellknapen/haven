use super::{audio, config::Config, tuya::Tuya, video};
use crate::camera::{Status, monitor::Shared};
use libwebrtc::{
    MediaType,
    audio_stream::native::NativeAudioStream,
    ice_candidate::IceCandidate,
    media_stream_track::MediaStreamTrack,
    peer_connection::{OfferOptions, PeerConnectionState},
    peer_connection_factory::native::PeerConnectionFactoryExt,
    peer_connection_factory::{IceServer, PeerConnectionFactory, RtcConfiguration},
    rtp_transceiver::{RtpTransceiverDirection, RtpTransceiverInit},
    session_description::{SdpType, SessionDescription},
    video_stream::native::{NativeVideoStream, NativeVideoStreamOptions},
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{
    sync::{mpsc, watch},
    task::JoinSet,
};
use tokio_stream::StreamExt;

enum Event {
    Candidate(String),
    State(PeerConnectionState),
    Track(MediaStreamTrack),
}

pub(in crate::camera) async fn run(
    config: Config,
    shared: Arc<Mutex<Shared>>,
    listening: Arc<AtomicBool>,
    mut stopped: watch::Receiver<bool>,
) {
    let mut attempts = 0u32;
    loop {
        if *stopped.borrow() {
            return;
        }
        {
            let mut shared = shared.lock().unwrap();
            shared.video_frames = 0;
            shared.audio_samples = 0;
            shared.audio_packets = 0;
            shared.audio_error = None;
            shared.last_video = Instant::now();
            shared.last_audio = Instant::now();
            shared.status(Status::Connecting);
        }
        let result = attempt(
            config.clone(),
            shared.clone(),
            listening.clone(),
            &mut stopped,
        )
        .await;
        if *stopped.borrow() || result.is_ok() {
            return;
        }
        let message = result.unwrap_err();
        eprintln!("Camera connection: {message}");
        shared.lock().unwrap().status(Status::Failed(message));
        let delay = Duration::from_secs((2u64 << attempts.min(4)).min(30));
        attempts = attempts.saturating_add(1);
        tokio::select! {
            _ = stopped.changed() => return,
            _ = tokio::time::sleep(delay) => {},
        }
    }
}

fn send(events: &mpsc::Sender<Event>, event: Event, overflow: &AtomicBool) {
    if events.try_send(event).is_err() {
        overflow.store(true, Ordering::Relaxed);
    }
}

async fn attempt(
    config: Config,
    shared: Arc<Mutex<Shared>>,
    listening: Arc<AtomicBool>,
    stopped: &mut watch::Receiver<bool>,
) -> Result<(), String> {
    let mut tuya = tokio::select! {
        _ = stopped.changed() => return Ok(()),
        result = tokio::time::timeout(Duration::from_secs(120), Tuya::connect(config)) => {
            result.map_err(|_| "Tuya authentication timed out.")??
        }
    };
    let factory = PeerConnectionFactory::with_zero_playout_delay();
    factory.set_adm_recording_enabled(false);
    factory.set_adm_playout_enabled(false);
    let mut config = RtcConfiguration::default();
    config.ice_servers = tuya
        .ice_servers()
        .as_array()
        .unwrap()
        .iter()
        .map(|server| IceServer {
            urls: server["urls"]
                .as_array()
                .unwrap()
                .iter()
                .map(|url| url.as_str().unwrap().to_owned())
                .collect(),
            username: server["username"].as_str().unwrap().into(),
            password: server["credential"].as_str().unwrap().into(),
        })
        .collect();
    let pc = factory
        .create_peer_connection(config)
        .map_err(|_| "Cannot initialize native WebRTC.")?;
    let (events, mut incoming) = mpsc::channel(64);
    let overflow = Arc::new(AtomicBool::new(false));
    let candidates = events.clone();
    let lost = overflow.clone();
    pc.on_ice_candidate(Some(Box::new(move |candidate| {
        if candidate.sdp_mid() != "0" {
            return;
        }
        let value = candidate.to_string();
        if !value.contains(".local") {
            send(&candidates, Event::Candidate(value), &lost);
        }
    })));
    let states = events.clone();
    let lost = overflow.clone();
    pc.on_connection_state_change(Some(Box::new(move |state| {
        send(&states, Event::State(state), &lost)
    })));
    let lost = overflow.clone();
    pc.on_track(Some(Box::new(move |event| {
        send(&events, Event::Track(event.track), &lost)
    })));
    let (track_stop, track_stopped) = watch::channel(false);
    let mut tracks = JoinSet::new();
    let output_failed = Arc::new(AtomicBool::new(false));
    let buffer = Arc::new(Mutex::new(audio::Buffer::default()));
    let output = audio::output(buffer.clone(), listening.clone(), output_failed.clone());
    shared.lock().unwrap().audio_error = output.as_ref().err().cloned();
    let _output = output.ok();
    let result = async {
        for (kind, direction) in [
            (MediaType::Audio, RtpTransceiverDirection::SendRecv),
            (MediaType::Video, RtpTransceiverDirection::RecvOnly),
        ] {
            let transceiver = pc
                .add_transceiver_for_media(kind, RtpTransceiverInit {
                    direction,
                    stream_ids: vec![],
                    send_encodings: vec![],
                })
                .map_err(|_| "Cannot configure camera tracks.")?;
            if kind == MediaType::Video {
                let codecs = factory.get_rtp_receiver_capabilities(kind).codecs
                    .into_iter()
                    .filter(|codec| codec.mime_type.eq_ignore_ascii_case("video/H264"))
                    .collect::<Vec<_>>();
                if codecs.is_empty() {
                    return Err("The native receiver lacks the camera codec.".into());
                }
                transceiver.set_codec_preferences(codecs)
                    .map_err(|_| "Cannot configure camera codecs.")?;
            }
        }
        let offer = pc.create_offer(OfferOptions {
            offer_to_receive_audio: None,
            offer_to_receive_video: None,
            ..Default::default()
        }).await.map_err(|_| "Cannot create camera offer.")?;
        let sdp = camera_offer(&offer.to_string());
        pc.set_local_description(offer).await.map_err(|_| "Cannot set camera offer.")?;
        tuya.send("offer", &sdp).await?;
        let started = Instant::now();
        let mut remote_set = false;
        let mut pending = Vec::new();
        let mut recovering = None;
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        loop {
            tokio::select! {
                _ = stopped.changed() => return Ok(()),
                signal = tuya.next_signal() => {
                    let signal = signal?;
                    if signal.kind == "answer" {
                        if remote_set {
                            continue;
                        }
                        let answer = SessionDescription::parse(&signal.value, SdpType::Answer)
                            .map_err(|_| "Invalid camera answer.")?;
                        pc.set_remote_description(answer).await
                            .map_err(|_| "Camera answer was rejected.")?;
                        remote_set = true;
                        for candidate in pending.drain(..) {
                            pc.add_ice_candidate(candidate).await
                                .map_err(|_| "Camera ICE candidate was rejected.")?;
                        }
                    } else if signal.kind == "candidate" && !signal.value.trim().is_empty() {
                        let value = signal.value.trim().strip_prefix("a=")
                            .unwrap_or(signal.value.trim());
                        let candidate = IceCandidate::parse("0", 0, value)
                            .map_err(|_| "Invalid camera ICE candidate.")?;
                        if remote_set {
                            pc.add_ice_candidate(candidate).await
                                .map_err(|_| "Camera ICE candidate was rejected.")?;
                        } else if pending.len() < 64 {
                            pending.push(candidate);
                        } else {
                            return Err("Too many camera ICE candidates.".into());
                        }
                    }
                }
                event = incoming.recv() => match event {
                    Some(Event::Candidate(value)) => {
                        let value = value.trim().strip_prefix("a=").unwrap_or(value.trim());
                        tuya.send("candidate", &format!("a={value}")).await?;
                    }
                    Some(Event::State(PeerConnectionState::Failed)) => {
                        return Err("Camera WebRTC connection failed.".into());
                    }
                    Some(Event::State(PeerConnectionState::Disconnected)) => {
                        recovering = Some(Instant::now());
                    }
                    Some(Event::State(PeerConnectionState::Connected)) => {
                        recovering = None;
                    }
                    Some(Event::Track(track)) => {
                        tracks.spawn(receive(
                            track,
                            shared.clone(),
                            buffer.clone(),
                            listening.clone(),
                            track_stopped.clone(),
                        ));
                    }
                    None => return Err("Native camera receiver stopped.".into()),
                    _ => {},
                },
                result = tracks.join_next(), if !tracks.is_empty() => {
                    result.ok_or("Camera track ended.")?
                        .map_err(|_| "Native media task failed.")??;
                    return Err("Camera media track ended.".into());
                }
                _ = tick.tick() => {
                    if overflow.swap(false, Ordering::Relaxed) {
                        return Err("Camera signaling queue overflowed.".into());
                    }
                    let stats = tokio::time::timeout(Duration::from_secs(2), pc.get_stats())
                        .await.map_err(|_| "Camera health check timed out.")?
                        .map_err(|_| "Cannot check camera media health.")?;
                    let audio_packets = stats.iter().filter_map(|stat| match stat {
                        libwebrtc::stats::RtcStats::InboundRtp(stat)
                            if stat.stream.kind == "audio" => Some(stat.received.packets_received),
                        _ => None,
                    }).sum();
                    {
                        let mut shared = shared.lock().unwrap();
                        if audio_packets > shared.audio_packets {
                            shared.last_audio = Instant::now();
                            shared.audio_packets = audio_packets;
                            shared.revision += 1;
                            (shared.notify)();
                        }
                        if shared.video_frames == 0 && started.elapsed() > Duration::from_secs(45) {
                            return Err("Camera negotiation timed out without decoded video.".into());
                        }
                        if shared.video_frames > 0 && shared.last_video.elapsed() > Duration::from_secs(8) {
                            return Err("Camera video stopped arriving.".into());
                        }
                        if output_failed.swap(false, Ordering::Relaxed) {
                            shared.audio_error = Some("Audio output was interrupted.".into());
                            shared.revision += 1;
                            (shared.notify)();
                        }
                    }
                    if recovering.is_some_and(|since: Instant| since.elapsed() > Duration::from_secs(20)) {
                        return Err("Camera connection recovery timed out.".into());
                    }
                }
            }
        }
    }.await;
    let _ = track_stop.send(true);
    pc.close();
    while tracks.join_next().await.is_some() {}
    tuya.close().await;
    result
}

fn camera_offer(sdp: &str) -> String {
    sdp.lines()
        .filter(|line| !line.starts_with("a=extmap"))
        .collect::<Vec<_>>()
        .join("\r\n")
        + "\r\n"
}

async fn receive(
    track: MediaStreamTrack,
    shared: Arc<Mutex<Shared>>,
    buffer: Arc<Mutex<audio::Buffer>>,
    listening: Arc<AtomicBool>,
    mut stopped: watch::Receiver<bool>,
) -> Result<(), String> {
    match track {
        MediaStreamTrack::Video(track) => {
            let mut stream = NativeVideoStream::with_options(
                track,
                NativeVideoStreamOptions {
                    queue_size_frames: Some(2),
                },
            );
            loop {
                let frame = tokio::select! {
                    _ = stopped.changed() => return Ok(()),
                    frame = stream.next() => frame.ok_or("Camera video track ended.")?,
                };
                let frame = video::frame(frame)?;
                shared.lock().unwrap().video(frame);
            }
        }
        MediaStreamTrack::Audio(track) => {
            let mut stream = NativeAudioStream::new(track, 8000, 1);
            loop {
                let frame = tokio::select! {
                    _ = stopped.changed() => return Ok(()),
                    frame = stream.next() => frame.ok_or("Camera audio track ended.")?,
                };
                if frame.sample_rate != 8000 || frame.num_channels != 1 {
                    return Err("Unexpected decoded camera audio format.".into());
                }
                if listening.load(Ordering::Relaxed) {
                    buffer.lock().unwrap().push(&frame.data);
                }
                let mut shared = shared.lock().unwrap();
                if shared.audio_samples == 0 {
                    shared.revision += 1;
                    (shared.notify)();
                }
                shared.audio_samples += frame.data.len() as u64;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_camera_ice_credentials_and_removes_unsupported_extensions() {
        let input = "v=0\r\na=extmap-allow-mixed\r\nm=audio 9 UDP/TLS/RTP/SAVPF 0\r\na=ice-ufrag:example\r\na=extmap:1 urn:example\r\na=recvonly\r\n";
        assert_eq!(
            camera_offer(input),
            "v=0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 0\r\na=ice-ufrag:example\r\na=recvonly\r\n"
        );
    }
}
