use std::time::{Duration, SystemTime};

use crate::input::KeyEvent;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Change {
    Open,
    Close,
}

#[derive(Default)]
pub(crate) struct Gesture {
    down: bool,
    first_press: Option<SystemTime>,
    open: bool,
}

impl Gesture {
    pub fn handle(&mut self, event: KeyEvent, threshold: Duration) -> Option<Change> {
        match event {
            KeyEvent::Press(at) if !self.down => {
                self.down = true;
                if self
                    .first_press
                    .take()
                    .and_then(|first| at.duration_since(first).ok())
                    .is_some_and(|elapsed| elapsed <= threshold)
                {
                    self.open = true;
                    return Some(Change::Open);
                }
                self.first_press = Some(at);
            }
            KeyEvent::Release => {
                self.down = false;
                if std::mem::take(&mut self.open) {
                    return Some(Change::Close);
                }
            }
            KeyEvent::Press(_) => {}
        }
        None
    }

    pub fn dismiss(&mut self) {
        self.open = false;
        self.first_press = None;
    }
}

#[cfg(test)]
mod tests {
    use std::time::UNIX_EPOCH;

    use super::*;

    const THRESHOLD: Duration = Duration::from_millis(500);

    fn press(ms: u64) -> KeyEvent {
        KeyEvent::Press(UNIX_EPOCH + Duration::from_millis(ms))
    }

    #[test]
    fn opens_at_boundary_only_after_release_and_closes_on_next_release() {
        let mut gesture = Gesture::default();
        assert_eq!(gesture.handle(press(0), THRESHOLD), None);
        assert_eq!(gesture.handle(press(100), THRESHOLD), None);
        assert_eq!(gesture.handle(KeyEvent::Release, THRESHOLD), None);
        assert_eq!(gesture.handle(press(500), THRESHOLD), Some(Change::Open));
        assert_eq!(
            gesture.handle(KeyEvent::Release, THRESHOLD),
            Some(Change::Close)
        );
        assert_eq!(gesture.handle(press(510), THRESHOLD), None);
    }

    #[test]
    fn late_press_starts_a_new_pair() {
        let mut gesture = Gesture::default();
        gesture.handle(press(0), THRESHOLD);
        gesture.handle(KeyEvent::Release, THRESHOLD);
        assert_eq!(gesture.handle(press(501), THRESHOLD), None);
        gesture.handle(KeyEvent::Release, THRESHOLD);
        assert_eq!(gesture.handle(press(600), THRESHOLD), Some(Change::Open));
    }

    #[test]
    fn clicking_does_not_count_as_a_key_release() {
        let mut gesture = Gesture::default();
        gesture.handle(press(0), THRESHOLD);
        gesture.handle(KeyEvent::Release, THRESHOLD);
        gesture.handle(press(100), THRESHOLD);
        gesture.dismiss();
        assert_eq!(gesture.handle(press(110), THRESHOLD), None);
        assert_eq!(gesture.handle(KeyEvent::Release, THRESHOLD), None);
        assert_eq!(gesture.handle(press(200), THRESHOLD), None);
    }
}
