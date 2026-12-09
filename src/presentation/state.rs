use crate::companion::domain::session::{Page, Session};

pub(crate) struct Camera {
    pub(crate) name: &'static str,
    pub(crate) baby: bool,
}

pub(crate) struct State {
    pub(crate) live: super::camera_connection::Connection,
    pub(crate) session: Session,
    pub(crate) unlock_requested: bool,
    pub(crate) focused: Option<usize>,
    pub(crate) clock: String,
    pub(crate) cameras: Vec<Camera>,
    pub(crate) living_room_on: bool,
    pub(crate) nursery_light_on: bool,
    pub(crate) scene: &'static str,
}

impl Default for State {
    fn default() -> Self {
        Self {
            live: super::camera_connection::Connection::default(),
            session: Session::default(),
            unlock_requested: false,
            focused: None,
            clock: "--:--".into(),
            living_room_on: true,
            nursery_light_on: false,
            scene: "EVENING",
            cameras: [
                ("FRONT DOOR", false),
                ("DRIVEWAY", false),
                ("NURSERY", true),
                ("CRIB 2", true),
                ("PLAYROOM", true),
                ("NAP ROOM", true),
            ]
            .into_iter()
            .map(|(name, baby)| Camera { name, baby })
            .collect(),
        }
    }
}

impl State {
    pub(crate) fn navigate(&mut self, page: Page) {
        if self.session.navigate(page).is_ok() {
            self.focused = None;
        }
    }
}
