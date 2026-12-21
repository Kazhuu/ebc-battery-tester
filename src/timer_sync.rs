//! Shared running time for telemetry, charging limits and device minute updates.
//! The controller decides when running is confirmed and authorizes each update.

use web_time::{Duration, Instant};

use crate::device::MAX_TIMER_SYNC_MINUTES;

pub(crate) struct TimerSync {
    running_since: Option<Instant>,
    accumulated: Duration,
    last_sync_minute: u64,
}

impl TimerSync {
    /// Restore elapsed time paused, without replaying previously elapsed minutes.
    pub(crate) fn new(elapsed_seconds: u64) -> Self {
        Self {
            running_since: None,
            accumulated: Duration::from_secs(elapsed_seconds),
            last_sync_minute: elapsed_seconds / 60,
        }
    }

    pub(crate) fn start_fresh(&mut self) {
        *self = Self::new(0);
    }

    pub(crate) fn resume(&mut self, now: Instant) {
        if self.running_since.is_none() {
            self.running_since = Some(now);
        }
    }

    pub(crate) fn stop(&mut self, now: Instant) {
        if let Some(started) = self.running_since.take() {
            self.accumulated += now.saturating_duration_since(started);
        }
    }

    pub(crate) fn elapsed(&self, now: Instant) -> Duration {
        self.running_since.map_or(self.accumulated, |started| {
            self.accumulated + now.saturating_duration_since(started)
        })
    }

    /// Return only the current minute, even when a tick skipped several boundaries.
    pub(crate) fn next_timer_sync(&mut self, now: Instant) -> Option<u16> {
        let minute = self.elapsed(now).as_secs() / 60;
        if self.running_since.is_some() && minute > self.last_sync_minute {
            self.last_sync_minute = minute;
            (minute <= u64::from(MAX_TIMER_SYNC_MINUTES)).then_some(minute as u16)
        } else {
            None
        }
    }

    #[cfg(test)]
    pub(crate) fn replace(&mut self, elapsed_seconds: u64, running: bool) {
        *self = Self::new(elapsed_seconds);
        if running {
            self.resume(Instant::now());
        }
    }

    #[cfg(test)]
    pub(crate) fn set_accumulated_for_test(&mut self, seconds: u64) {
        self.accumulated = Duration::from_secs(seconds);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restored_time_stays_paused_and_does_not_replay_minutes() {
        let mut clock = TimerSync::new(179);
        let now = Instant::now() + Duration::from_secs(3600);
        assert_eq!(clock.elapsed(now), Duration::from_secs(179));
        assert_eq!(clock.next_timer_sync(now), None);
        clock.resume(now);
        assert_eq!(clock.next_timer_sync(now), None);
        assert_eq!(clock.next_timer_sync(now + Duration::from_secs(1)), Some(3));
    }

    #[test]
    fn timer_sync_counts_running_minutes_across_a_long_pause_and_resets_on_start() {
        let mut clock = TimerSync::new(0);
        let start = Instant::now();
        clock.resume(start);
        let at = |s| start + Duration::from_secs(s);
        assert_eq!(clock.next_timer_sync(at(59)), None);
        assert_eq!(clock.next_timer_sync(at(60)), Some(1));
        assert_eq!(clock.next_timer_sync(at(90)), None);
        clock.stop(at(90));
        let resumed = 90 + 2 * 3600;
        assert_eq!(clock.next_timer_sync(at(resumed)), None);
        clock.resume(at(resumed));
        assert_eq!(clock.next_timer_sync(at(resumed + 29)), None);
        assert_eq!(clock.next_timer_sync(at(resumed + 30)), Some(2));
        assert_eq!(clock.next_timer_sync(at(resumed + 150)), Some(4));
        clock.stop(at(resumed + 150));
        clock.start_fresh();
        clock.resume(at(resumed + 160));
        assert_eq!(clock.next_timer_sync(at(resumed + 219)), None);
        assert_eq!(clock.next_timer_sync(at(resumed + 220)), Some(1));
    }
}
