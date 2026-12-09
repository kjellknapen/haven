pub(crate) mod camera_connection;
mod cameras;
mod components;
mod home;
mod palette;
#[cfg(test)]
mod previews;
mod state;

pub(crate) use state::State;

mod screen;
pub(crate) use screen::{handle_key, view};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::companion::domain::session::Page;
    use rune::{Key, KeyEvent, Runtime};

    fn tap(runtime: &mut Runtime<State>, key: &str) {
        let (x, y) = runtime.find(key).expect(key);
        runtime.pointer_down(x, y);
        runtime.pointer_up(x, y);
        runtime.frame(0.0);
    }

    #[test]
    fn baby_mode_hides_navigation_until_exit_is_confirmed() {
        let mut runtime = previews::runtime(State::default(), (1280.0, 800.0));
        runtime.frame(0.0);
        tap(&mut runtime, "baby");
        tap(&mut runtime, "lock-baby");
        assert!(runtime.state.session.is_locked());
        assert!(runtime.find("home").is_none());
        tap(&mut runtime, "unlock");
        tap(&mut runtime, "cancel-unlock");
        assert!(runtime.state.session.is_locked());
        tap(&mut runtime, "unlock");
        tap(&mut runtime, "confirm-unlock");
        assert_eq!(runtime.state.session.page(), Page::Home);
        assert!(!runtime.state.session.is_locked());
        assert!(runtime.find("home").is_some());
    }

    #[test]
    fn android_back_cannot_unlock_baby_mode() {
        let mut runtime = previews::runtime(State::default(), (1280.0, 800.0));
        runtime.on_key = Some(handle_key);
        runtime.state.session.lock_baby_mode();
        runtime.frame(0.0);
        for expected_prompt in [true, false, true] {
            runtime.key(KeyEvent {
                key: Key::Escape,
                mods: rune::Mods::default(),
            });
            runtime.frame(0.0);
            assert!(runtime.state.session.is_locked());
            assert_eq!(runtime.state.unlock_requested, expected_prompt);
        }
    }
}
