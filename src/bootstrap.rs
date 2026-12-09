use crate::presentation::{State, view};
use rune::AppSpec;

pub(crate) const FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/Inter.ttf"),
    include_bytes!("../assets/fonts/ChakraPetch-Bold.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono.ttf"),
];

pub(crate) fn run() {
    rune::run(AppSpec {
        fonts: FONTS,
        families: ("Inter", "JetBrains Mono"),
        min_size: Some((360.0, 540.0)),
        on_key: Some(crate::presentation::handle_key),
        setup: Some(setup),
        poll: Some(poll),
        scenes: &[
            ("home", |_| {}),
            ("baby", |state: &mut State| state.session.lock_baby_mode()),
            ("focus", |state: &mut State| {
                state.session.lock_baby_mode();
                state.focused = Some(2);
            }),
            ("unlock", |state: &mut State| {
                state.session.lock_baby_mode();
                state.unlock_requested = true;
            }),
        ],
        ..AppSpec::new("Haven", (1440.0, 960.0), State::default, view)
    });
}

fn setup(state: &mut State, wake: rune::Waker) {
    if std::env::args().any(|arg| {
        matches!(
            arg.as_str(),
            "--snap" | "--frames" | "--first-pixels" | "--tree" | "--trace" | "--strip"
        )
    }) {
        return;
    }
    state.live.setup(wake);
}

fn poll(state: &mut State, _: f64, tx: &mut rune::Tx) -> bool {
    let now = time::OffsetDateTime::now_local().ok();
    let clock = now
        .map(|now| format!("{:02}:{:02}", now.hour(), now.minute()))
        .unwrap_or_else(|| "--:--".into());
    let clock_changed = state.clock != clock;
    state.clock = clock;
    if state.session.page() == crate::companion::domain::session::Page::Baby {
        tx.wake_after(std::time::Duration::from_secs(
            60 - now.map_or(0, |now| now.second() as u64),
        ));
    }
    let listening = crate::presentation::camera_connection::should_listen(state);
    state.live.poll(listening) || clock_changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_refreshes_without_camera_frames_and_schedules_the_next_minute() {
        let mut state = State::default();
        state.session.lock_baby_mode();
        state.clock = "stale".into();
        let mut runtime = rune::Runtime::new(state, view, (1280.0, 800.0), rune::Env::default());
        runtime.poll = Some(poll);
        runtime.frame(0.0);
        let now = time::OffsetDateTime::now_local().unwrap();
        assert_eq!(
            runtime.state.clock,
            format!("{:02}:{:02}", now.hour(), now.minute())
        );
        assert!(
            runtime
                .wake_deadline()
                .is_some_and(|deadline| deadline > 0.0 && deadline <= 60.0)
        );
    }
}
