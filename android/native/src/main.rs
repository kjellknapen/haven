#![forbid(unsafe_code)]

mod bootstrap;
#[path = "../../../src/camera/status.rs"]
mod camera;
mod presentation;
mod transport;

fn main() {
    if bootstrap::run().is_err() {
        eprintln!("Haven tablet host stopped");
        std::process::exit(1);
    }
}
