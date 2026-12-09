use crate::{
    camera::Status,
    presentation::{self, State, camera_connection},
    transport,
};
use rune::{
    Env, Key, KeyEvent, Runtime,
    render::cpu_boot::{CpuPainter, Scene, Target},
};
use serde_json::json;
use std::{
    fs,
    io::{self, BufWriter, Write},
    os::unix::fs::PermissionsExt,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

enum Event {
    Input(u8, Vec<u8>),
    Camera(u8, Vec<u8>),
    CameraStopped,
    Quit,
}
type Output = Arc<Mutex<BufWriter<io::Stdout>>>;

struct Helper(Child);
impl Drop for Helper {
    fn drop(&mut self) {
        self.0.stdin.take();
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if self.0.try_wait().ok().flatten().is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn helper(
    events: mpsc::SyncSender<Event>,
    output: Output,
    listening: Arc<AtomicBool>,
) -> io::Result<Helper> {
    let executable = std::env::current_exe()?;
    let directory = executable
        .parent()
        .ok_or_else(|| io::Error::other("missing app directory"))?;
    let path = directory.join("camera.json");
    let metadata = fs::symlink_metadata(&path)?;
    if !metadata.is_file() || metadata.len() > 65536 || metadata.permissions().mode() & 0o077 != 0 {
        return Err(io::Error::other("private camera configuration required"));
    }
    let configuration = fs::read(&path)?;
    let mut child = Command::new(directory.join("haven-camera-audio"))
        .arg("--tablet")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    child.stdin.as_mut().unwrap().write_all(&configuration)?;
    child.stdin.as_mut().unwrap().write_all(b"\n")?;
    let mut input = child.stdout.take().unwrap();
    std::thread::spawn(move || {
        while let Ok((kind, data)) = transport::read(&mut input, 65542) {
            if kind == 2 {
                if data.len() < 6 {
                    break;
                }
                if listening.load(Ordering::Relaxed)
                    && transport::write(&mut *output.lock().unwrap(), 2, &data).is_err()
                {
                    let _ = events.send(Event::Quit);
                    return;
                }
            } else if events.send(Event::Camera(kind, data)).is_err() {
                return;
            }
        }
        let _ = events.send(Event::CameraStopped);
    });
    Ok(Helper(child))
}

fn nursery_state() -> State {
    let mut state = State::default();
    state.focused = None;
    state
}

fn nursery_runtime() -> Runtime<State> {
    let mut runtime = Runtime::new(
        nursery_state(),
        presentation::view,
        (800.0, 480.0),
        Env::default(),
    );
    for font in [
        include_bytes!("../../../assets/fonts/Inter.ttf").as_slice(),
        include_bytes!("../../../assets/fonts/ChakraPetch-Bold.ttf").as_slice(),
        include_bytes!("../../../assets/fonts/JetBrainsMono.ttf").as_slice(),
    ] {
        runtime.add_font(font.to_vec());
    }
    runtime.set_font_families("Inter", "JetBrains Mono");
    runtime.on_key = Some(presentation::handle_key);
    runtime
}

pub(crate) fn run() -> io::Result<()> {
    let output: Output = Arc::new(Mutex::new(BufWriter::new(io::stdout())));
    let listening = Arc::new(AtomicBool::new(false));
    let (events, inbox) = mpsc::sync_channel(64);
    let inputs = events.clone();
    std::thread::spawn(move || {
        let mut input = io::stdin();
        while let Ok((kind, data)) = transport::read(&mut input, 64) {
            if inputs.send(Event::Input(kind, data)).is_err() {
                return;
            }
        }
        let _ = inputs.send(Event::Quit);
    });
    let mut runtime = nursery_runtime();
    let _helper = helper(events, output.clone(), listening.clone()).ok();
    if _helper.is_none() {
        runtime.state.live.status = Some(Status::Failed("Private camera setup is missing".into()));
    }
    let mut size = (800, 480);
    let mut painter = CpuPainter::new(1);
    let mut pixels = Vec::new();
    frame(
        &mut runtime,
        &mut painter,
        size,
        &mut pixels,
        &output,
        &listening,
    )?;
    while let Ok(event) = inbox.recv() {
        let mut changed = true;
        match event {
            Event::Quit => break,
            Event::CameraStopped => {
                runtime.state.live.source_live = false;
                runtime.state.live.audio_receiving = false;
                runtime.state.live.status = Some(Status::Disconnected);
            }
            Event::Camera(1, data) => {
                let url = std::str::from_utf8(&data).map_err(io::Error::other)?;
                if !url.starts_with("rtsp://127.0.0.1:") || url.len() > 160 {
                    return Err(io::Error::other("invalid video address"));
                }
                transport::write(&mut *output.lock().unwrap(), 4, &data)?;
            }
            Event::Camera(3, data) if data.len() == 2 => {
                let connection = &mut runtime.state.live;
                changed = connection.source_live != (data[0] == 1)
                    || connection.audio_receiving != (data[1] == 1);
                connection.source_live = data[0] == 1;
                connection.audio_receiving = data[1] == 1;
                if changed {
                    connection.update();
                }
            }
            Event::Input(1, data) if data.len() == 8 => {
                let width = u32::from_be_bytes(data[..4].try_into().unwrap());
                let height = u32::from_be_bytes(data[4..].try_into().unwrap());
                if !(320..=1920).contains(&width)
                    || !(240..=1920).contains(&height)
                    || width * height > 2073600
                {
                    return Err(io::Error::other("invalid viewport"));
                }
                size = (width, height);
                runtime.set_viewport((width as f32, height as f32), 1.0);
            }
            Event::Input(kind @ (2 | 3 | 8), data) if data.len() == 8 => {
                let x = f32::from_be_bytes(data[..4].try_into().unwrap());
                let y = f32::from_be_bytes(data[4..].try_into().unwrap());
                if !x.is_finite()
                    || !y.is_finite()
                    || x < 0.0
                    || y < 0.0
                    || x > size.0 as f32
                    || y > size.1 as f32
                {
                    continue;
                }
                changed = pointer_event(&mut runtime, kind, x, y);
            }
            Event::Input(4, data) if data.is_empty() => {
                runtime.key(KeyEvent {
                    key: Key::Escape,
                    mods: rune::Mods::default(),
                });
            }
            Event::Input(5, data) if data.is_empty() => {
                runtime.state.live.player_ready = true;
                runtime.state.live.update();
            }
            Event::Input(6, data) if data.is_empty() => {
                runtime.state.live.player_ready = false;
                runtime.state.live.status =
                    Some(Status::Failed("Camera playback unavailable".into()));
            }
            Event::Input(7, data) if data.is_empty() => {
                runtime.state.focused = None;
            }
            _ => return Err(io::Error::other("invalid tablet message")),
        }
        if changed {
            frame(
                &mut runtime,
                &mut painter,
                size,
                &mut pixels,
                &output,
                &listening,
            )?;
        }
    }
    Ok(())
}

fn settle_frame(runtime: &mut Runtime<State>) {
    runtime.settle_all();
    runtime.frame(0.0);
    runtime.settle_all();
    runtime.frame(0.0);
}

fn pointer_event(runtime: &mut Runtime<State>, kind: u8, x: f32, y: f32) -> bool {
    if kind != 3 {
        runtime.pointer_down(x, y);
    }
    if kind != 2 {
        runtime.pointer_up(x, y);
        return true;
    }
    false
}

fn frame(
    runtime: &mut Runtime<State>,
    painter: &mut CpuPainter,
    size: (u32, u32),
    pixels: &mut Vec<u8>,
    output: &Output,
    listening: &AtomicBool,
) -> io::Result<()> {
    let data = render_frame(runtime, painter, size, pixels)?;
    let enabled = camera_connection::should_listen(&runtime.state);
    if listening.swap(enabled, Ordering::Relaxed) != enabled {
        transport::write(&mut *output.lock().unwrap(), 3, &[u8::from(enabled)])?;
    }
    transport::write(&mut *output.lock().unwrap(), 1, &data)
}

fn render_frame(
    runtime: &mut Runtime<State>,
    painter: &mut CpuPainter,
    (width, height): (u32, u32),
    pixels: &mut Vec<u8>,
) -> io::Result<Vec<u8>> {
    settle_frame(runtime);
    painter.fill_masks(&mut runtime.text.atlas);
    let elements = runtime.elements();
    let video = elements
        .iter()
        .find(|e| e.key.as_deref() == Some("camera-picture-2"))
        .filter(|_| runtime.state.live.is_live())
        .filter(|e| e.visible[2] >= 16.0 && e.visible[3] >= 16.0)
        .map(|e| e.visible);
    let overlays: Vec<_> = elements
        .iter()
        .filter(|e| {
            e.key.as_deref().is_some_and(|key| {
                key.starts_with("camera-overlay-") || matches!(key, "camera-mute" | "back-to-grid")
            })
        })
        .filter(|e| !e.exiting && e.visible[2] > 0.0 && e.visible[3] > 0.0)
        .map(|e| e.visible)
        .collect();
    let buttons: Vec<_> = elements.iter().filter(|e| e.focusable && !e.inert && !e.exiting && e.visible[2] > 0.0 && e.visible[3] > 0.0)
        .map(|e| json!({"label":e.label.as_deref().or(e.key.as_deref()).unwrap_or("Haven control"),"rect":e.visible})).collect();
    let metadata = serde_json::to_vec(
        &json!({"width":width,"height":height,"video":video,"fill":true,"overlays":overlays,"buttons":buttons}),
    )
    .map_err(io::Error::other)?;
    let mut data = Vec::with_capacity(4 + metadata.len() + width as usize * height as usize * 4);
    data.extend_from_slice(&(metadata.len() as u32).to_be_bytes());
    data.extend_from_slice(&metadata);
    pixels.resize(width as usize * height as usize * 4, 0);
    let scene = Scene::new(
        &runtime.instances,
        &runtime.text.atlas,
        &runtime.images,
        (width, height),
        runtime.clear_color(),
    )
    .srgb_blend(runtime.srgb_blend())
    .font_smoothing(runtime.font_smoothing());
    painter
        .paint(&scene, &mut Target::new(pixels, width, height))
        .map_err(|_| io::Error::other("software rendering failed"))?;
    data.extend_from_slice(pixels);
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedicated_launch_starts_on_the_muted_grid() {
        let state = nursery_state();
        assert_eq!(state.focused, None);
        assert!(!camera_connection::should_listen(&state));
    }

    #[test]
    fn unchanged_frames_preserve_every_pixel_and_layout() {
        let mut runtime = nursery_runtime();
        let mut painter = CpuPainter::new(1);
        let mut pixels = Vec::new();
        for size in [(800, 480), (800, 444), (640, 480)] {
            runtime.set_viewport((size.0 as f32, size.1 as f32), 1.0);
            let first = render_frame(&mut runtime, &mut painter, size, &mut pixels).unwrap();
            let repeated = render_frame(&mut runtime, &mut painter, size, &mut pixels).unwrap();
            assert!(first == repeated, "unchanged frame lost pixels or layout");
            painter.forget();
            let fresh = render_frame(&mut runtime, &mut painter, size, &mut Vec::new()).unwrap();
            assert!(
                repeated == fresh,
                "retained pixels differ from a full repaint"
            );
        }
    }

    #[test]
    fn baby_video_fills_the_tile_and_detail_only_has_back_and_mute() {
        for size in [(800.0, 480.0), (800.0, 444.0), (800.0, 1280.0)] {
            let mut runtime = nursery_runtime();
            runtime.set_viewport(size, 1.0);
            settle_frame(&mut runtime);
            let elements = runtime.elements();
            for index in 2..6 {
                let tile = elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some(&format!("camera-{index}")))
                    .unwrap();
                let picture = elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some(&format!("camera-picture-{index}")))
                    .unwrap();
                assert!(picture.visible[2] >= tile.rect[2] - 4.0);
                assert!(picture.visible[3] >= tile.rect[3] - 4.0);
                assert!(tile.rect[1] + tile.rect[3] <= size.1 + 1.0);
            }
            let (x, y) = runtime.find("camera-2").unwrap();
            assert!(!pointer_event(&mut runtime, 2, x, y));
            assert!(pointer_event(&mut runtime, 3, x, y));
            settle_frame(&mut runtime);
            assert!(runtime.find("unlock").is_none());
            let mut controls: Vec<_> = runtime
                .elements()
                .into_iter()
                .filter(|e| e.focusable)
                .map(|e| e.key.unwrap())
                .collect();
            controls.sort();
            assert_eq!(controls, ["back-to-grid", "camera-mute"]);
            let detail = runtime
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("camera-picture-2"))
                .unwrap();
            assert!(detail.visible[2] >= size.0 - 8.0);
            assert!(detail.visible[3] >= size.1 - 8.0);
            let mut painter = CpuPainter::new(1);
            let mut pixels = Vec::new();
            let frame = render_frame(
                &mut runtime,
                &mut painter,
                (size.0 as u32, size.1 as u32),
                &mut pixels,
            )
            .unwrap();
            let length = u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize;
            let metadata: serde_json::Value =
                serde_json::from_slice(&frame[4..4 + length]).unwrap();
            assert_eq!(metadata["fill"], true);
            assert!(metadata["video"].is_null());
            assert_eq!(metadata["overlays"].as_array().unwrap().len(), 5);
            runtime.state.live.source_live = true;
            runtime.state.live.player_ready = true;
            runtime.state.live.update();
            let frame = render_frame(
                &mut runtime,
                &mut painter,
                (size.0 as u32, size.1 as u32),
                &mut pixels,
            )
            .unwrap();
            let length = u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize;
            let metadata: serde_json::Value =
                serde_json::from_slice(&frame[4..4 + length]).unwrap();
            assert!(metadata["video"].as_array().is_some());
            runtime.set_viewport((size.0, size.1 - 36.0), 1.0);
            settle_frame(&mut runtime);
            for control in runtime.elements().into_iter().filter(|e| e.focusable) {
                assert!(control.rect[1] + control.rect[3] <= size.1 - 35.0);
                assert!(control.visible[3] >= 48.0);
            }
        }
    }

    #[test]
    fn detail_controls_receive_taps_above_the_camera() {
        let mut runtime = nursery_runtime();
        runtime.state.focused = Some(2);
        runtime.state.live.source_live = true;
        runtime.state.live.player_ready = true;
        runtime.state.live.audio_receiving = true;
        runtime.state.live.update();
        settle_frame(&mut runtime);
        for expected in [true, false] {
            let (x, y) = runtime.find("camera-mute").unwrap();
            assert!(pointer_event(&mut runtime, 8, x, y));
            settle_frame(&mut runtime);
            assert_eq!(runtime.state.live.muted, expected);
        }
        let (x, y) = runtime.find("back-to-grid").unwrap();
        assert!(pointer_event(&mut runtime, 8, x, y));
        settle_frame(&mut runtime);
        assert_eq!(runtime.state.focused, None);
    }

    #[test]
    fn focus_and_back_finish_their_layout_in_one_render() {
        let mut runtime = nursery_runtime();
        settle_frame(&mut runtime);
        let (x, y) = runtime.find("camera-2").unwrap();
        assert!(pointer_event(&mut runtime, 8, x, y));
        settle_frame(&mut runtime);
        assert_eq!(runtime.state.focused, Some(2));
        assert!(runtime.find("back-to-grid").is_some());
        assert_settled(&runtime);

        runtime.key(KeyEvent {
            key: Key::Escape,
            mods: rune::Mods::default(),
        });
        settle_frame(&mut runtime);
        assert_eq!(runtime.state.focused, None);
        assert!(runtime.find("back-to-grid").is_none());
        assert_settled(&runtime);

        runtime.state.live.source_live = true;
        runtime.state.live.player_ready = true;
        runtime.state.live.update();
        settle_frame(&mut runtime);
        assert!(
            runtime
                .elements()
                .iter()
                .any(|e| e.label.as_deref() == Some("NURSERY camera, LIVE"))
        );
    }

    fn assert_settled(runtime: &Runtime<State>) {
        for element in runtime.elements() {
            assert!(!element.exiting, "{} is still exiting", element.path);
            assert!(
                element
                    .rect
                    .iter()
                    .zip(element.target)
                    .all(|(position, target)| (position - target).abs() < 0.02),
                "{} is still moving",
                element.path
            );
            assert_eq!(element.opacity, 1.0, "{} is still fading", element.path);
        }
    }
}
