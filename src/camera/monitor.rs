use super::Status;
use super::infrastructure::{config::Config, lan_audio, receiver};
use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};
use tokio::sync::watch;

pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

pub struct Snapshot {
    pub name: String,
    pub status: Status,
    pub frame: Option<Frame>,
    pub video_frames: u64,
    pub audio_samples: u64,
    pub audio_packets: u64,
    pub audio_receiving: bool,
    pub audio_error: Option<String>,
}

pub(super) struct Shared {
    pub name: String,
    pub status: Status,
    pub frame: Option<Frame>,
    pub video_frames: u64,
    pub audio_samples: u64,
    pub audio_packets: u64,
    pub audio_error: Option<String>,
    pub last_video: Instant,
    pub last_audio: Instant,
    pub revision: u64,
    pub notify: Arc<dyn Fn() + Send + Sync>,
}

impl Shared {
    pub fn status(&mut self, status: Status) {
        self.status = status;
        self.frame = None;
        self.revision += 1;
        (self.notify)();
    }

    pub fn video(&mut self, frame: Frame) {
        self.frame = Some(frame);
        self.video_frames += 1;
        self.last_video = Instant::now();
        self.status = Status::Live;
        self.revision += 1;
        (self.notify)();
    }
}

pub struct Monitor {
    shared: Arc<Mutex<Shared>>,
    listening: Arc<AtomicBool>,
    stop: watch::Sender<bool>,
    revision: u64,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Monitor {
    pub fn start(path: &Path, notify: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        let config = Config::load(path)?;
        let shared = Arc::new(Mutex::new(Shared {
            name: config.cameras[0].name.clone(),
            status: Status::Connecting,
            frame: None,
            video_frames: 0,
            audio_samples: 0,
            audio_packets: 0,
            audio_error: None,
            last_video: Instant::now(),
            last_audio: Instant::now(),
            revision: 1,
            notify: Arc::new(notify),
        }));
        let listening = Arc::new(AtomicBool::new(false));
        let (stop, stopped) = watch::channel(false);
        let worker_shared = shared.clone();
        let worker_listening = listening.clone();
        let worker = std::thread::Builder::new()
            .name("haven-camera".into())
            .spawn(move || {
                match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime.block_on(async {
                        let camera = &config.cameras[0];
                        let id = camera.id.clone();
                        let lan = camera.lan_audio.clone();
                        let lan_stopped = stopped.clone();
                        tokio::join!(
                            receiver::run(config, worker_shared, worker_listening, stopped),
                            lan_audio::run(id, lan, lan_stopped),
                        );
                    }),
                    Err(_) => worker_shared
                        .lock()
                        .unwrap()
                        .status(Status::Failed("Cannot start camera runtime.".into())),
                }
            })
            .map_err(|_| "Cannot start camera worker.")?;
        Ok(Self {
            shared,
            listening,
            stop,
            revision: 0,
            worker: Some(worker),
        })
    }

    pub fn listen(&self, enabled: bool) {
        self.listening.store(enabled, Ordering::Relaxed);
    }

    pub fn take_snapshot(&mut self) -> Option<Snapshot> {
        let mut shared = self.shared.lock().unwrap();
        if self.revision == shared.revision {
            return None;
        }
        self.revision = shared.revision;
        Some(Snapshot {
            name: shared.name.clone(),
            status: shared.status.clone(),
            frame: shared.frame.take(),
            video_frames: shared.video_frames,
            audio_samples: shared.audio_samples,
            audio_packets: shared.audio_packets,
            audio_receiving: shared.audio_packets > 0
                && shared.last_audio.elapsed() < std::time::Duration::from_secs(8),
            audio_error: shared.audio_error.clone(),
        })
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.listening.store(false, Ordering::Relaxed);
        let _ = self.stop.send(true);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delivers_latest_frames_and_requires_fresh_audio_packets() {
        let shared = Arc::new(Mutex::new(Shared {
            name: "Nursery".into(),
            status: Status::Connecting,
            frame: None,
            video_frames: 0,
            audio_samples: 0,
            audio_packets: 0,
            audio_error: None,
            last_video: Instant::now(),
            last_audio: Instant::now(),
            revision: 1,
            notify: Arc::new(|| {}),
        }));
        let (stop, _) = watch::channel(false);
        let mut monitor = Monitor {
            shared: shared.clone(),
            listening: Arc::new(AtomicBool::new(false)),
            stop,
            revision: 0,
            worker: None,
        };
        for value in [1, 2] {
            shared.lock().unwrap().video(Frame {
                width: 1,
                height: 1,
                bgra: vec![value; 4],
            });
        }
        let snapshot = monitor.take_snapshot().unwrap();
        assert_eq!(snapshot.video_frames, 2);
        assert_eq!(snapshot.frame.unwrap().bgra, vec![2; 4]);
        assert_eq!(snapshot.status, Status::Live);
        assert!(!snapshot.audio_receiving);
        assert!(monitor.take_snapshot().is_none());
        {
            let mut shared = shared.lock().unwrap();
            shared.audio_samples = 8000;
            shared.revision += 1;
        }
        assert!(!monitor.take_snapshot().unwrap().audio_receiving);
        {
            let mut shared = shared.lock().unwrap();
            shared.audio_packets = 1;
            shared.last_audio = Instant::now();
            shared.revision += 1;
        }
        assert!(monitor.take_snapshot().unwrap().audio_receiving);
        {
            let mut shared = shared.lock().unwrap();
            shared.last_audio = Instant::now() - std::time::Duration::from_secs(9);
            shared.revision += 1;
        }
        assert!(!monitor.take_snapshot().unwrap().audio_receiving);
        shared
            .lock()
            .unwrap()
            .status(Status::Failed("Connection lost.".into()));
        let snapshot = monitor.take_snapshot().unwrap();
        assert!(snapshot.frame.is_none());
        assert!(matches!(snapshot.status, Status::Failed(_)));
    }
}
