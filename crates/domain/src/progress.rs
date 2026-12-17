//! Keep one net word count per local calendar day, not a log of keystrokes.
//! The host supplies the calendar. Travelling never reassigns earlier work.
pub use jiff::civil::Date as Day;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    goal: u32,
    days: BTreeMap<Day, i64>,
}
impl Progress {
    pub fn goal(&self) -> u32 {
        self.goal
    }
    pub fn set_goal(&mut self, words: u32) {
        self.goal = words;
    }
    pub fn set_net(&mut self, day: Day, words: i64) {
        if words == 0 {
            self.days.remove(&day);
        } else {
            self.days.insert(day, words);
        }
    }
    pub fn record(&mut self, day: Day, delta: i64) {
        self.set_net(day, self.net(day).saturating_add(delta));
    }
    pub fn net(&self, day: Day) -> i64 {
        self.days.get(&day).copied().unwrap_or(0)
    }
    pub fn first(&self) -> Option<Day> {
        self.days.first_key_value().map(|(d, _)| *d)
    }
    pub fn days(&self) -> impl Iterator<Item = (Day, i64)> + '_ {
        self.days.iter().map(|(&d, &n)| (d, n))
    }
    /// Consecutive days of net growth. The current day gets until midnight.
    pub fn streak(&self, today: Day) -> usize {
        let mut date = if self.net(today) > 0 {
            Some(today)
        } else {
            today.yesterday().ok()
        };
        let mut count = 0;
        while let Some(d) = date {
            if self.net(d) <= 0 {
                break;
            }
            count += 1;
            date = d.yesterday().ok();
        }
        count
    }
    pub fn remaining(&self, day: Day) -> Option<u64> {
        if self.goal == 0 {
            return None;
        }
        let words = self.net(day);
        Some(if words >= 0 {
            u64::from(self.goal).saturating_sub(words as u64)
        } else {
            u64::from(self.goal).saturating_add(words.unsigned_abs())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn progress_crosses_leap_day_and_preserves_negative_revisions() {
        let today = Day::constant(2024, 3, 1);
        let leap = today.yesterday().unwrap();
        let mut p = Progress::default();
        assert_eq!(p.remaining(today), None);
        p.set_goal(200);
        p.record(leap, 12);
        p.record(leap.yesterday().unwrap(), 4);
        assert_eq!(p.streak(today), 2);
        p.record(today, -15);
        assert_eq!(p.remaining(today), Some(215));
        p.record(today, 234);
        assert_eq!(p.streak(today), 3);
        assert_eq!(p.remaining(today), Some(0));
        p.record(leap, -12);
        assert_eq!(p.streak(today), 1);
        assert_eq!(p.days().count(), 2);
        p.set_net(today, i64::MIN);
        assert_eq!(p.remaining(today), Some(i64::MIN.unsigned_abs() + 200));
    }
}
