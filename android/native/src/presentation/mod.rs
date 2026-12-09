pub(crate) mod camera_connection;
mod cameras;
#[allow(dead_code)]
#[path = "../../../../src/presentation/components.rs"]
mod components;
#[allow(dead_code)]
#[path = "../../../../src/presentation/palette.rs"]
mod palette;
mod screen;
mod state;
pub(crate) use screen::{handle_key, view};
pub(crate) use state::State;
