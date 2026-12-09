use super::{
    State,
    components::{body, button},
    palette::{BONE, INK, PANEL},
};
use crate::{
    camera::{Monitor, Status, configuration_path},
    companion::domain::session::Page,
};
use rune::{Cx, El, NativeSurface, Waker, col};

pub(super) const NURSERY: usize = 2;

#[derive(Default)]
pub(crate) struct Connection {
    pub monitor: Option<Monitor>,
    pub surface: NativeSurface,
    pub status: Option<Status>,
    pub name: Option<String>,
    pub muted: bool,
    pub audio_receiving: bool,
    pub audio_error: Option<String>,
    wake: Option<Waker>,
}

impl Connection {
    pub fn setup(&mut self, wake: Waker) {
        self.surface.set_waker(wake.clone());
        self.wake = Some(wake);
        self.connect();
    }

    fn connect(&mut self) {
        self.monitor = None;
        self.surface.clear();
        self.audio_receiving = false;
        self.audio_error = None;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        match Monitor::start(&configuration_path(), move || wake()) {
            Ok(monitor) => {
                self.monitor = Some(monitor);
                self.status = Some(Status::Connecting);
            }
            Err(message) => {
                self.status = Some(Status::Failed(message));
            }
        }
    }

    pub fn picture(&self, picture: El, cover: bool) -> El {
        picture.native_surface(
            &self.surface,
            if cover {
                rune::SurfaceFit::Fill
            } else {
                rune::SurfaceFit::Fit
            },
        )
    }

    pub fn is_live(&self) -> bool {
        self.status == Some(Status::Live)
    }

    pub fn audio_label(&self, focused: bool) -> &'static str {
        if self.audio_error.is_some() {
            "AUDIO UNAVAILABLE"
        } else if !self.audio_receiving {
            "NO CAMERA AUDIO"
        } else if self.muted || !focused {
            "AUDIO MUTED"
        } else {
            "LISTENING"
        }
    }

    pub fn poll(&mut self, listening: bool) -> bool {
        let Some(monitor) = &mut self.monitor else {
            return false;
        };
        monitor.listen(listening);
        let Some(snapshot) = monitor.take_snapshot() else {
            return false;
        };
        self.name = Some(snapshot.name);
        self.status = Some(snapshot.status);
        self.audio_receiving = snapshot.audio_receiving;
        self.audio_error = snapshot.audio_error;

        if !self.is_live() {
            self.surface.clear();
        }
        if let Some(frame) = snapshot.frame {
            let bytes = rune::native_surface::ByteFrame {
                width: frame.width,
                height: frame.height,
                format: rune::native_surface::Format::Bgra,
                color: rune::native_surface::ColorInfo::default(),
                planes: [frame.bgra, Vec::new()],
            };
            #[cfg(target_os = "macos")]
            let result = rune::native_surface::macos::PixelBuffer::from_bytes(&bytes)
                .and_then(|buffer| self.surface.push(buffer, snapshot.video_frames));
            #[cfg(not(target_os = "macos"))]
            let result = self.surface.push_bytes(bytes, snapshot.video_frames);
            if let Err(message) = result {
                self.status = Some(Status::Failed(format!(
                    "Cannot display camera frame: {message}"
                )));
                self.surface.clear();
                self.monitor = None;
            }
        }
        true
    }
}

pub(crate) fn should_listen(state: &State) -> bool {
    state.live.is_live()
        && state.live.audio_receiving
        && state.live.audio_error.is_none()
        && state.focused == Some(NURSERY)
        && !state.live.muted
        && !state.unlock_requested
        && matches!(state.session.page(), Page::Baby | Page::Cameras)
}

pub(super) fn controls(state: &State, cx: &Cx<State>, dark: bool) -> El {
    let mut controls = col().gap(8.0).child(
        button(
            cx,
            "camera-connect",
            if state.live.monitor.is_some() {
                "DISCONNECT CAMERA"
            } else {
                "CONNECT CAMERA"
            },
            if dark { PANEL } else { BONE },
            if dark { BONE } else { INK },
        )
        .on_press(|state: &mut State| {
            if state.live.monitor.is_some() {
                state.live.monitor = None;
                state.live.status = Some(Status::Disconnected);
                state.live.surface.clear();
            } else {
                state.live.connect();
            }
        }),
    );
    if state.focused == Some(NURSERY) && state.live.is_live() {
        controls = controls.child(
            button(
                cx,
                "camera-mute",
                if state.live.muted {
                    "UNMUTE CAMERA"
                } else {
                    "MUTE CAMERA"
                },
                if dark { PANEL } else { BONE },
                if dark { BONE } else { INK },
            )
            .on_press(|state: &mut State| state.live.muted = !state.live.muted),
        );
    }
    if let Some(Status::Failed(message)) = &state.live.status {
        controls = controls.child(body(message, if dark { BONE } else { INK }).max_w(320.0));
    }
    controls
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_focused_live_nursery_can_play_audio() {
        let mut state = State::default();
        state.live.status = Some(Status::Live);
        state.live.audio_receiving = true;
        state.session.navigate(Page::Baby).unwrap();
        assert!(!should_listen(&state));
        state.focused = Some(NURSERY);
        assert!(should_listen(&state));
        state.live.audio_receiving = false;
        assert!(!should_listen(&state));
        state.live.audio_receiving = true;
        state.live.audio_error = Some("Audio output unavailable.".into());
        assert!(!should_listen(&state));
        state.live.audio_error = None;
        state.live.muted = true;
        assert!(!should_listen(&state));
        state.live.muted = false;
        state.unlock_requested = true;
        assert!(!should_listen(&state));
        state.unlock_requested = false;
        state.focused = Some(3);
        assert!(!should_listen(&state));
        state.focused = Some(NURSERY);
        state.live.status = Some(Status::Connecting);
        assert!(!should_listen(&state));
    }
}
