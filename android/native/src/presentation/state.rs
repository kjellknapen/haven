use super::camera_connection;

pub(crate) struct Camera {
    pub(crate) name: &'static str,
    pub(crate) baby: bool,
}

pub(crate) struct State {
    pub(crate) live: camera_connection::Connection,
    pub(crate) focused: Option<usize>,
    pub(crate) cameras: Vec<Camera>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            live: camera_connection::Connection::default(),
            focused: None,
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
