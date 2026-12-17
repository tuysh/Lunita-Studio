//! A timed writing session is deliberately transient. The time source is
//! monotonic. Pauses stop both the countdown and the word counter.
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Running,
    Paused,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SprintReport {
    pub phase: Phase,
    pub remaining: Duration,
    pub elapsed: Duration,
    pub words: i64,
}

#[derive(Clone, Debug)]
pub struct Sprint {
    total: Duration,
    remaining: Duration,
    words: i64,
    start: Option<(Instant, i64)>,
    finished: bool,
}
impl Sprint {
    pub fn new(minutes: u16, now: Instant, net: i64) -> Self {
        let total = Duration::from_secs(u64::from(minutes.clamp(1, 180)) * 60);
        Self {
            total,
            remaining: total,
            words: 0,
            start: Some((now, net)),
            finished: false,
        }
    }
    pub fn report(&self, now: Instant, net: i64) -> SprintReport {
        let (remaining, words) = if let Some((at, base)) = self.start {
            (
                self.remaining
                    .saturating_sub(now.saturating_duration_since(at)),
                self.words.saturating_add(net.saturating_sub(base)),
            )
        } else {
            (self.remaining, self.words)
        };
        let phase = if self.finished || remaining.is_zero() {
            Phase::Finished
        } else if self.start.is_some() {
            Phase::Running
        } else {
            Phase::Paused
        };
        SprintReport {
            phase,
            remaining,
            elapsed: self.total.saturating_sub(remaining),
            words,
        }
    }
    pub fn pause(&mut self, now: Instant, net: i64) {
        let report = self.report(now, net);
        self.start = None;
        self.words = report.words;
        self.remaining = report.remaining;
        self.finished = report.phase == Phase::Finished;
    }
    pub fn resume(&mut self, now: Instant, net: i64) {
        if !self.finished && self.start.is_none() {
            self.start = Some((now, net));
        }
    }
    pub fn finish(&mut self, now: Instant, net: i64) -> SprintReport {
        self.pause(now, net);
        self.finished = true;
        self.report(now, net)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_active_time_and_edits_count() {
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        let mut session = Sprint::new(1, start, 91);
        session.pause(at(10), 103);
        let paused = session.report(at(100), 105);
        assert_eq!(paused.words, 12);
        assert_eq!(paused.phase, Phase::Paused);
        assert_eq!(paused.remaining.as_secs(), 50);
        session.resume(at(108), 119);
        session.resume(at(110), 122);
        let report = session.report(at(158), 115);
        assert_eq!(report.words, 8);
        assert_eq!(report.elapsed.as_secs(), 60);
        assert_eq!(report.phase, Phase::Finished);
        session.finish(at(158), 115);
        session.resume(at(180), 182);
        assert_eq!(session.report(at(250), 592), report);
    }
    #[test]
    fn finishing_early_freezes_the_result_and_keeps_negative_progress() {
        let start = Instant::now();
        let mut session = Sprint::new(25, start, 0);
        let report = session.finish(start + Duration::from_secs(84), -22);
        assert_eq!(report.phase, Phase::Finished);
        assert_eq!(report.words, -22);
        assert_eq!(report.elapsed.as_secs(), 84);
        assert_eq!(session.report(start + Duration::from_secs(500), 3), report);
    }
}
