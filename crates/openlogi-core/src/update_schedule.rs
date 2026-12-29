//! When the next update check is owed.
//!
//! The agent asks for the app while its window is closed, the settings app for
//! itself while it is open. Both follow this one clock.

use std::time::{Duration, SystemTime};

/// The least time between two checks.
const CHECK_PERIOD: Duration = Duration::from_hours(24);

/// How often to ask [`UpdateSchedule::take_due`]. A sleep or timer stands still
/// while the machine sleeps, so one 24-hour wait would take days on a laptop.
pub const TICK: Duration = Duration::from_mins(30);

/// The daily clock of one process.
#[derive(Debug, Default)]
pub struct UpdateSchedule {
    last: Option<SystemTime>,
}

impl UpdateSchedule {
    /// A clock whose last check was at `now`.
    #[must_use]
    pub fn checked_at(now: SystemTime) -> Self {
        Self { last: Some(now) }
    }

    /// Whether a check is owed at `now`; if so it counts as done.
    ///
    /// A clock set back reads as owed: a second check in a day costs one small
    /// request, a skipped one could last as long as the jump.
    pub fn take_due(&mut self, now: SystemTime) -> bool {
        let due = self.last.is_none_or(|last| {
            now.duration_since(last)
                .map_or(true, |since| since >= CHECK_PERIOD)
        });
        if due {
            self.last = Some(now);
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_is_owed_at_first_then_once_a_day() {
        let start = SystemTime::UNIX_EPOCH + CHECK_PERIOD * 100;
        let mut schedule = UpdateSchedule::default();
        assert!(schedule.take_due(start));
        assert!(!schedule.take_due(start + CHECK_PERIOD / 2));
        assert!(schedule.take_due(start + CHECK_PERIOD));
        assert!(!schedule.take_due(start + CHECK_PERIOD + TICK));
    }

    #[test]
    fn a_clock_set_back_does_not_postpone_the_next_check() {
        let start = SystemTime::UNIX_EPOCH + CHECK_PERIOD * 100;
        let mut schedule = UpdateSchedule::checked_at(start);
        assert!(!schedule.take_due(start));
        assert!(schedule.take_due(start - CHECK_PERIOD));
    }
}
