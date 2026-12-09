#![forbid(unsafe_code)]

use std::{path::Path, process::ExitCode, time::Duration};

async fn media(path: &Path) -> Result<(), String> {
    let mut monitor = haven::camera::Monitor::start(path, || {})?;
    let mut previous = None;
    let mut reported = std::time::Instant::now();
    loop {
        if let Some(snapshot) = monitor.take_snapshot() {
            if previous.as_ref() != Some(&snapshot.status) {
                println!("Camera receiver: {:?}", snapshot.status);
                if let Some(frame) = &snapshot.frame {
                    println!("Decoded video size: {}x{}.", frame.width, frame.height);
                }
                previous = Some(snapshot.status.clone());
            }
            if reported.elapsed() >= Duration::from_secs(5) {
                println!(
                    "Video frames: {}; incoming audio packets: {}.",
                    snapshot.video_frames, snapshot.audio_packets
                );
                reported = std::time::Instant::now();
            }
            if snapshot.video_frames >= 10
                && snapshot.audio_samples > 0
                && snapshot.audio_packets > 0
                && let Some(frame) = snapshot.frame
            {
                println!(
                    "Decoded {} video frames at {}x{} and {} decoded mono audio samples. Playback is muted.",
                    snapshot.video_frames, frame.width, frame.height, snapshot.audio_samples
                );
                if let Some(message) = snapshot.audio_error {
                    println!("Audio output: {message}");
                }
                return Ok(());
            }
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let path = haven::camera::configuration_path();
    let args: Vec<_> = std::env::args().skip(1).collect();
    let receive_media = match args.as_slice() {
        [] => false,
        [arg] if arg == "--media" => true,
        _ => {
            eprintln!("Usage: haven-camera-probe [--media]");
            return ExitCode::FAILURE;
        }
    };
    let check = async {
        if receive_media {
            media(&path).await
        } else {
            haven::camera::probe(&path).await
        }
    };
    match tokio::time::timeout(Duration::from_secs(120), check).await {
        Ok(Ok(())) => {
            if receive_media {
                return ExitCode::SUCCESS;
            }
            println!(
                "Tuya authentication, MQTT subscription and camera WebRTC configuration succeeded."
            );
            println!("Video and audio have not been connected or verified.");
            ExitCode::SUCCESS
        }
        Ok(Err(message)) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
        Err(_) => {
            eprintln!(
                "Camera probe timed out; the requested connection checks did not all succeed."
            );
            ExitCode::FAILURE
        }
    }
}
