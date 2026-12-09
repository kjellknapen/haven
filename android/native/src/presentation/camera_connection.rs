use super::State;
use crate::camera::Status;
use rune::El;

pub(super) const NURSERY: usize = 2;

pub(crate) struct Connection {
    pub status: Option<Status>,
    pub name: Option<String>,
    pub muted: bool,
    pub audio_receiving: bool,
    pub source_live: bool,
    pub player_ready: bool,
}

impl Default for Connection {
    fn default() -> Self {
        Self {
            status: Some(Status::Connecting),
            name: Some("NURSERY".into()),
            muted: false,
            audio_receiving: false,
            source_live: false,
            player_ready: false,
        }
    }
}

impl Connection {
    pub fn picture(&self, picture: El, _: bool) -> El {
        picture
    }

    pub fn is_live(&self) -> bool {
        self.status == Some(Status::Live)
    }

    pub fn update(&mut self) {
        self.status = Some(if self.source_live && self.player_ready {
            Status::Live
        } else {
            Status::Connecting
        });
    }

    pub fn audio_label(&self, focused: bool) -> &'static str {
        if !self.audio_receiving {
            "NO CAMERA AUDIO"
        } else if self.muted || !focused {
            "AUDIO MUTED"
        } else {
            "LISTENING"
        }
    }
}

pub(crate) fn should_listen(state: &State) -> bool {
    state.live.is_live()
        && state.live.audio_receiving
        && !state.live.muted
        && state.focused == Some(NURSERY)
}
