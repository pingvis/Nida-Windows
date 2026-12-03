//! Fixed cadence accounting independent of the wait primitive.
use std::time::{Duration, Instant};

/// PTS wakes must not bypass the existing output cap at faster playback speeds.
pub(super) fn picture_deadline_allowed(source_fps: f64, speed: f64, output_fps: u32) -> bool {
    output_fps == 0
        || (source_fps <= f64::from(output_fps)
            && source_fps * speed.abs() <= f64::from(output_fps))
}

/// Work consumes the remaining slot. Over-budget decoding waits zero rather
/// than paying another full interval and falling to half throughput.
pub(super) fn next_wait(deadline: Instant, now: Instant) -> Duration {
    deadline.saturating_duration_since(now)
}

/// Consume due slots at wake-up. Early commands preserve the upcoming deadline;
/// a stall permits one catch-up iteration before restarting in the future.
pub(super) fn on_wake(deadline: &mut Instant, interval: Duration, now: Instant) {
    if *deadline <= now {
        *deadline += interval;
        if *deadline <= now {
            *deadline = now + interval;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picture_deadlines_preserve_source_and_effective_rate_caps() {
        assert!(picture_deadline_allowed(60.0, 1.0, 60));
        assert!(picture_deadline_allowed(30.0, 2.0, 60));
        assert!(picture_deadline_allowed(60.0, 0.5, 60));
        assert!(!picture_deadline_allowed(60.0, 2.0, 60));
        assert!(!picture_deadline_allowed(30.0, 4.0, 60));
        assert!(!picture_deadline_allowed(75.0, 0.5, 60));
        assert!(picture_deadline_allowed(75.0, 2.0, 0));
    }

    #[test]
    fn over_budget_decode_does_not_add_another_frame_of_wait() {
        let start = Instant::now();
        let interval = Duration::from_millis(16);
        let decode = Duration::from_millis(17);
        let mut now = start;
        let mut deadline = start + interval;
        for _ in 0..100 {
            now += decode;
            let wait = next_wait(deadline, now);
            assert_eq!(
                wait,
                Duration::ZERO,
                "a decoder already over budget must not be paced at half throughput"
            );
            now += wait;
            on_wake(&mut deadline, interval, now);
        }
    }

    #[test]
    fn early_commands_preserve_the_pending_deadline() {
        let start = Instant::now();
        let interval = Duration::from_millis(10);
        let mut deadline = start + interval;
        for millis in 1..10 {
            let now = start + Duration::from_millis(millis);
            assert_eq!(next_wait(deadline, now), deadline - now);
            on_wake(&mut deadline, interval, now);
            assert_eq!(deadline, start + interval);
        }
        on_wake(&mut deadline, interval, start + interval);
        assert_eq!(next_wait(deadline, start + interval), interval);
        assert_eq!(deadline, start + interval * 2);
    }

    #[test]
    fn decoding_uses_the_remaining_slot_and_stalls_do_not_burst() {
        let start = Instant::now();
        let interval = Duration::from_millis(10);
        let mut deadline = start + interval;
        for millis in [4, 14, 24] {
            let now = start + Duration::from_millis(millis);
            let wait = next_wait(deadline, now);
            assert_eq!(wait, Duration::from_millis(6));
            on_wake(&mut deadline, interval, now + wait);
        }
        let stalled = start + Duration::from_secs(1);
        assert_eq!(next_wait(deadline, stalled), Duration::ZERO);
        on_wake(&mut deadline, interval, stalled);
        assert_eq!(deadline, stalled + interval);
    }
}

/// Scheduling policy shared by CPU and GPU decoders. Native timer/event waits
/// and GPU readiness stay in their platform-specific delivery components.
pub(super) struct DecodeClock {
    deadline: Instant,
    max_gap: Duration,
}

impl DecodeClock {
    pub fn new(now: Instant, interval: Duration, max_gap: Duration) -> Self {
        Self {
            deadline: now + interval,
            max_gap,
        }
    }

    pub fn deadline(&self) -> Instant {
        self.deadline
    }

    /// Consume an elapsed timer slot when work starts, not when it finishes.
    /// Otherwise a timer wake decodes its frame, then finds its old deadline
    /// expired and immediately decodes again before the following slot.
    pub fn wake(&mut self, now: Instant, interval: Duration) {
        on_wake(&mut self.deadline, interval, now);
    }

    /// Upstream's draw-driven policy: the show leads while it keeps drawing;
    /// the decoder's timer takes over when those draws stop arriving.
    pub fn drawn(
        &mut self,
        now: Instant,
        period: Duration,
        observed: Option<Duration>,
    ) -> Duration {
        let apart = observed.map_or(period, |apart| apart.max(period));
        self.deadline = now + apart.saturating_mul(2).min(self.max_gap);
        period
    }

    pub fn resume(&mut self, now: Instant) {
        self.deadline = now;
    }

    /// Work consumes this slot. A running clip also needs occasional ticks
    /// when its source or show runs slowly, so its playhead can keep time.
    pub fn wait(&self, now: Instant, suspended: bool, since_tick: Duration) -> Duration {
        let wait = next_wait(self.deadline, now);
        if suspended {
            wait
        } else {
            wait.min(self.max_gap.saturating_sub(since_tick))
        }
    }
}

#[cfg(test)]
mod hybrid_clock_tests {
    use super::*;

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }
    fn clock(now: Instant, interval: u64) -> DecodeClock {
        DecodeClock::new(now, ms(interval), ms(90))
    }

    #[test]
    fn timer_ticks_do_not_create_a_second_immediate_decode() {
        let start = Instant::now();
        let mut clock = clock(start, 10);
        for n in 1..=100 {
            let tick = start + ms(n * 10);
            clock.wake(tick, ms(10));
            assert_eq!(clock.deadline(), tick + ms(10));
            assert_eq!(clock.wait(tick + ms(3), false, ms(3)), ms(7));
        }
    }

    #[test]
    fn commands_between_ticks_do_not_move_the_next_slot() {
        let start = Instant::now();
        let mut clock = clock(start, 10);
        for n in 1..10 {
            clock.wake(start + ms(n), ms(10));
            assert_eq!(clock.deadline(), start + ms(10));
            assert_eq!(clock.wait(start + ms(n), false, ms(n)), ms(10 - n));
        }
    }

    #[test]
    fn show_draws_lead_and_the_timer_resumes_when_they_stop() {
        let start = Instant::now();
        let mut clock = clock(start, 20);
        for n in 0..5 {
            let tick = start + ms(n * 30);
            assert_eq!(clock.drawn(tick, ms(20), Some(ms(30))), ms(20));
            clock.wake(tick, ms(20));
            assert_eq!(clock.deadline(), tick + ms(60));
            assert_eq!(clock.wait(tick + ms(4), false, ms(4)), ms(56));
        }
        let fallback = clock.deadline();
        clock.wake(fallback, ms(20));
        assert_eq!(clock.wait(fallback + ms(3), false, ms(3)), ms(17));
    }

    #[test]
    fn a_stall_resynchronizes_without_a_catch_up_burst() {
        let start = Instant::now();
        let mut clock = clock(start, 10);
        clock.wake(start + ms(1000), ms(10));
        assert_eq!(clock.deadline(), start + ms(1010));
        assert_eq!(clock.wait(start + ms(1002), false, ms(2)), ms(8));
    }

    #[test]
    fn decode_cost_is_absorbed_and_an_overrun_does_not_add_a_full_wait() {
        let start = Instant::now();
        let mut clock = clock(start, 10);
        clock.wake(start + ms(10), ms(10));
        assert_eq!(clock.wait(start + ms(14), false, ms(4)), ms(6));
        assert_eq!(clock.wait(start + ms(24), false, ms(14)), Duration::ZERO);
        clock.wake(start + ms(24), ms(10));
        assert_eq!(clock.wait(start + ms(25), false, ms(1)), ms(5));
    }

    #[test]
    fn slow_shows_keep_the_playhead_alive_but_suspension_stays_quiet() {
        let start = Instant::now();
        let mut clock = clock(start, 250);
        assert_eq!(clock.drawn(start, ms(20), Some(ms(1000))), ms(20));
        assert_eq!(clock.deadline(), start + ms(90));
        assert_eq!(clock.wait(start + ms(30), false, ms(30)), ms(60));
        let suspended = DecodeClock::new(start, ms(250), ms(90));
        assert_eq!(suspended.wait(start + ms(30), true, ms(30)), ms(220));
    }

    #[test]
    fn resuming_discards_a_suspended_deadline() {
        let start = Instant::now();
        let mut clock = clock(start, 250);
        let resumed = start + ms(40);
        clock.resume(resumed);
        clock.wake(resumed, ms(10));
        assert_eq!(clock.wait(resumed + ms(2), false, ms(2)), ms(8));
    }
}
