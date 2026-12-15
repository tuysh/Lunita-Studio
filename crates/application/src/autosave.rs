//! Debounce ordinary edits without ever postponing a long writing session
//! indefinitely. The driving adapter owns the monotonic clock and timer.
use std::time::{Duration, Instant};

const PAUSE: Duration = Duration::from_millis(500);
const INTERVAL: Duration = Duration::from_secs(10);

/// The next save is due on a pause or ten seconds after the first edit,
/// whichever comes first. Drop the schedule once a write starts.
#[derive(Debug, Clone, Copy)]
pub struct Autosave {
    due: Instant,
    limit: Instant,
}

impl Autosave {
    pub fn new(now: Instant) -> Self {
        Self {
            due: now + PAUSE,
            limit: now + INTERVAL,
        }
    }

    pub fn edited(&mut self, now: Instant) {
        // If the clock already expired, a late callback still owes us a save.
        if now < self.due {
            self.due = (now + PAUSE).min(self.limit);
        }
    }

    pub fn remaining(&self, now: Instant) -> Duration {
        self.due.saturating_duration_since(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_edit_extends_the_quiet_period_until_the_deadline() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut schedule = Autosave::new(start);
        assert_eq!(schedule.remaining(at(300)), Duration::from_millis(200));
        for i in 1..=33 {
            schedule.edited(at(i * 300));
            assert_eq!(
                schedule.remaining(at(i * 300)),
                Duration::from_millis(500.min(10000 - i * 300))
            );
        }
        assert_eq!(schedule.remaining(at(10000)), Duration::ZERO);
        schedule.edited(at(10001));
        assert_eq!(schedule.remaining(at(10001)), Duration::ZERO);
        let mut next = Autosave::new(at(10001));
        next.edited(at(10502));
        assert_eq!(next.remaining(at(10502)), Duration::ZERO);
    }
}
