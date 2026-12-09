#![forbid(unsafe_code)]

pub mod companion;

#[cfg(feature = "camera")]
pub mod camera;

#[cfg(feature = "ui")]
mod bootstrap;
#[cfg(feature = "ui")]
mod presentation;

#[cfg(feature = "ui")]
pub fn run() {
    bootstrap::run();
}

#[cfg(all(feature = "ui", target_os = "android"))]
rune::android_main!(run);
