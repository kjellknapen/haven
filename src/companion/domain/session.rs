#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Home,
    Cameras,
    Baby,
    Controls,
}

#[derive(Debug, PartialEq, Eq)]
pub struct BabyModeLocked;

#[derive(Default)]
pub struct Session {
    page: Page,
    baby_mode_locked: bool,
}

impl Session {
    pub fn page(&self) -> Page {
        self.page
    }

    pub fn is_locked(&self) -> bool {
        self.baby_mode_locked
    }

    pub fn navigate(&mut self, page: Page) -> Result<(), BabyModeLocked> {
        if self.baby_mode_locked && page != Page::Baby {
            return Err(BabyModeLocked);
        }
        self.page = page;
        Ok(())
    }

    pub fn lock_baby_mode(&mut self) {
        self.page = Page::Baby;
        self.baby_mode_locked = true;
    }

    pub fn confirm_exit_baby_mode(&mut self) {
        self.baby_mode_locked = false;
        self.page = Page::Home;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_at_home_and_allows_ordinary_navigation() {
        let mut session = Session::default();
        assert_eq!(session.page(), Page::Home);
        assert!(!session.is_locked());
        for page in [Page::Cameras, Page::Baby, Page::Controls, Page::Home] {
            assert_eq!(session.navigate(page), Ok(()));
            assert_eq!(session.page(), page);
        }
    }

    #[test]
    fn lock_enters_baby_mode_and_blocks_all_other_destinations() {
        let mut session = Session::default();
        session.lock_baby_mode();
        for page in [Page::Home, Page::Cameras, Page::Controls] {
            assert_eq!(session.navigate(page), Err(BabyModeLocked));
            assert_eq!(session.page(), Page::Baby);
            assert!(session.is_locked());
        }
        assert_eq!(session.navigate(Page::Baby), Ok(()));
    }

    #[test]
    fn only_explicit_exit_restores_home_navigation() {
        let mut session = Session::default();
        session.lock_baby_mode();
        session.confirm_exit_baby_mode();
        assert!(!session.is_locked());
        assert_eq!(session.page(), Page::Home);
        assert_eq!(session.navigate(Page::Controls), Ok(()));
    }
}
