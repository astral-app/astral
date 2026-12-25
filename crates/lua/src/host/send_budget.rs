use std::collections::VecDeque;
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(60);

/// How many gateway frames all plugins together may send in a minute.
pub const FRAMES: usize = 60;

/// How many of those may be presence updates, so calls never wait behind them.
pub const PRESENCES: usize = 20;

pub struct Budget {
    frames: VecDeque<Instant>,
    presences: VecDeque<Instant>,
}

fn wait(sent: &mut VecDeque<Instant>, most: usize, now: Instant) -> Option<Duration> {
    while sent
        .front()
        .is_some_and(|sent| now.duration_since(*sent) >= WINDOW)
    {
        sent.pop_front();
    }

    (sent.len() >= most).then(|| WINDOW.saturating_sub(now.duration_since(sent[0])))
}

impl Budget {
    pub const fn new() -> Self {
        Self {
            frames: VecDeque::new(),
            presences: VecDeque::new(),
        }
    }

    pub fn take(&mut self, now: Instant) -> Result<(), Duration> {
        if let Some(wait) = wait(&mut self.frames, FRAMES, now) {
            return Err(wait);
        }

        self.frames.push_back(now);
        Ok(())
    }

    pub fn take_presence(&mut self, now: Instant) -> Result<(), Duration> {
        if let Some(wait) = wait(&mut self.presences, PRESENCES, now) {
            return Err(wait);
        }

        self.take(now)?;
        self.presences.push_back(now);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presences_leave_room_for_calls() {
        let mut budget = Budget::new();
        let start = Instant::now();

        for _ in 0..PRESENCES {
            assert_eq!(budget.take_presence(start), Ok(()));
        }

        assert_eq!(budget.take_presence(start), Err(WINDOW));

        for _ in PRESENCES..FRAMES {
            assert_eq!(budget.take(start), Ok(()));
        }

        assert_eq!(budget.take(start), Err(WINDOW));
        assert_eq!(budget.take(start + WINDOW), Ok(()));
        assert_eq!(budget.take_presence(start + WINDOW), Ok(()));
    }
}
