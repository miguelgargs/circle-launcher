use std::time::Duration;

#[derive(Default)]
pub(crate) struct Gesture {
    first_tap: Option<u32>,
}

impl Gesture {
    /// A pair of activations toggles the wheel. The 32-bit Wayland clock wraps.
    pub fn tap(&mut self, time: u32, threshold: Duration) -> bool {
        let paired = self.first_tap.replace(time).is_some_and(|first| {
            Duration::from_millis(u64::from(time.wrapping_sub(first))) <= threshold
        });
        if paired {
            self.clear();
        }
        paired
    }

    pub fn clear(&mut self) {
        self.first_tap = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THRESHOLD: Duration = Duration::from_millis(500);

    #[test]
    fn pairs_at_the_boundary_and_does_not_reuse_the_second_tap() {
        let mut gesture = Gesture::default();
        assert!(!gesture.tap(0, THRESHOLD));
        assert!(gesture.tap(500, THRESHOLD));
        assert!(!gesture.tap(501, THRESHOLD));
        assert!(gesture.tap(600, THRESHOLD));
    }

    #[test]
    fn late_tap_starts_a_new_pair() {
        let mut gesture = Gesture::default();
        assert!(!gesture.tap(0, THRESHOLD));
        assert!(!gesture.tap(501, THRESHOLD));
        assert!(gesture.tap(600, THRESHOLD));
    }

    #[test]
    fn matches_across_wayland_clock_wrap() {
        let mut gesture = Gesture::default();
        assert!(!gesture.tap(u32::MAX - 399, THRESHOLD));
        assert!(gesture.tap(100, THRESHOLD));
    }

    #[test]
    fn clearing_discards_a_pending_tap() {
        let mut gesture = Gesture::default();
        assert!(!gesture.tap(0, THRESHOLD));
        gesture.clear();
        assert!(!gesture.tap(100, THRESHOLD));
    }
}
