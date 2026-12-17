//! Protection is separate from autosave. Only completed, committed revisions
//! can enter the rotating archive. Manual copies never count toward retention.
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

pub const AUTOMATIC_LIMIT: usize = 10;
const INTERVAL: Duration = Duration::from_secs(15 * 60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backup {
    pub key: String,
    pub source: PathBuf,
    pub title: String,
    pub words: usize,
    pub created: i64,
    pub bytes: u64,
    pub kind: BackupKind,
}

#[derive(Default)]
pub struct Catalog {
    pub entries: Vec<Backup>,
    pub unreadable: usize,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum BackupKind {
    Automatic,
    Manual,
}

pub struct BackupSchedule {
    checked: Instant,
    revision: u64,
}

impl BackupSchedule {
    pub fn new(now: Instant) -> Self {
        Self {
            checked: now,
            revision: 0,
        }
    }
    pub fn remaining(&self, now: Instant) -> Duration {
        INTERVAL.saturating_sub(now.saturating_duration_since(self.checked))
    }
    pub fn due(&self, now: Instant, committed: u64, leaving: bool) -> bool {
        committed > self.revision && (leaving || self.remaining(now).is_zero())
    }
    pub fn completed(&mut self, now: Instant, committed: u64) {
        self.checked = now;
        self.revision = committed;
    }
    pub fn failed(&mut self, now: Instant) {
        self.checked = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn close_covers_the_last_edit_without_duplicating_an_idle_session() {
        let now = Instant::now();
        let mut s = BackupSchedule::new(now);
        assert!(!s.due(now, 0, true));
        assert!(!s.due(now, 1, false));
        assert!(s.due(now, 1, true));
        let later = now + INTERVAL;
        assert!(s.due(later, 4, false));
        s.completed(later, 4);
        assert!(!s.due(later + INTERVAL, 4, true));
        assert!(!s.due(later, 5, false));
        assert!(s.due(later, 5, true));
        s.failed(later);
        assert!(s.due(later + INTERVAL, 5, false));
    }
}
