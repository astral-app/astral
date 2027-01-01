use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub const MAX_ERRORS: usize = 5;
pub const COUNTED_FOR: Duration = Duration::from_mins(10);

#[derive(Default)]
pub struct RecentErrors(VecDeque<Instant>);

impl RecentErrors {
    pub fn add(&mut self, now: Instant) -> bool {
        self.0
            .retain(|earlier| now.saturating_duration_since(*earlier) < COUNTED_FOR);
        self.0.push_back(now);

        self.0.len() >= MAX_ERRORS
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stops(apart: Duration) -> bool {
        let start = Instant::now();
        let mut errors = RecentErrors::default();

        (0..20).any(|index| errors.add(start + apart * index))
    }

    #[test]
    fn many_errors_at_once_stop_an_addon() {
        assert!(stops(Duration::ZERO));
        assert!(stops(Duration::from_secs(1)));
    }

    #[test]
    fn a_rare_error_never_stops_an_addon() {
        assert!(!stops(COUNTED_FOR));
        assert!(!stops(Duration::from_hours(24)));
    }

    #[test]
    fn a_fresh_start_forgets_earlier_errors() {
        let now = Instant::now();
        let mut errors = RecentErrors::default();

        for _ in 1..MAX_ERRORS {
            assert!(!errors.add(now));
        }

        errors.clear();
        assert!(!errors.add(now));
    }
}
