//! A single device scan at a time; the show only polls its result.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// Workers left behind in a driver that never returned, before discovery
/// stops starting new ones. Each holds a thread for the rest of the session.
const MOST_ABANDONED: usize = 2;

pub(super) struct Discovery<T> {
    reply: Option<Receiver<T>>,
    /// When the outstanding scan started.
    started: Option<Instant>,
    /// Scans given up on: their threads may still be inside the driver.
    abandoned: usize,
    /// The last-resort stall has been reported.
    gave_up: bool,
}

impl<T> Default for Discovery<T> {
    fn default() -> Self {
        Self {
            reply: None,
            started: None,
            abandoned: 0,
            gave_up: false,
        }
    }
}

/// A scan that has not returned for longer than it should.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stall {
    /// Given up on; the next request starts a new worker.
    Abandoned,
    /// Too many workers are stuck already; no further scans will start.
    GaveUp,
}

impl<T: Send + 'static> Discovery<T> {
    /// False when a scan is already running. A driver stuck in enumeration
    /// must not accumulate threads every time the reconnect timer expires.
    pub fn start(&mut self, scan: impl FnOnce() -> T + Send + 'static) -> std::io::Result<bool> {
        self.start_at(Instant::now(), scan)
    }

    fn start_at(
        &mut self,
        now: Instant,
        scan: impl FnOnce() -> T + Send + 'static,
    ) -> std::io::Result<bool> {
        if self.reply.is_some() {
            return Ok(false);
        }
        let (send, reply) = mpsc::channel();
        std::thread::Builder::new()
            .name("camera-discovery".into())
            .spawn(move || {
                // The manager can go away while an OS call is still running.
                let _ = send.send(scan());
            })?;
        self.reply = Some(reply);
        self.started = Some(now);
        Ok(true)
    }

    /// No waiting, including when a worker ended without sending a result.
    pub fn take(&mut self) -> Option<Result<T, ()>> {
        match self.reply.as_ref()?.try_recv() {
            Ok(found) => {
                self.reply = None;
                self.started = None;
                Some(Ok(found))
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.reply = None;
                self.started = None;
                Some(Err(()))
            }
        }
    }

    /// A scan outstanding for `after` is stuck in the OS. Leave its thread
    /// behind so rediscovery and manual rescans can start again, up to
    /// [`MOST_ABANDONED`] times; past that, keep waiting on the last one.
    /// Each stall is reported once.
    pub fn stalled(&mut self, now: Instant, after: Duration) -> Option<Stall> {
        let started = self.started?;
        if now.saturating_duration_since(started) < after {
            return None;
        }
        if self.abandoned < MOST_ABANDONED {
            self.abandoned += 1;
            self.reply = None;
            self.started = None;
            return Some(Stall::Abandoned);
        }
        if self.gave_up {
            return None;
        }
        self.gave_up = true;
        Some(Stall::GaveUp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn completed<T: Send + 'static>(scan: &mut Discovery<T>) -> Result<T, ()> {
        let until = Instant::now() + Duration::from_secs(2);
        loop {
            if let Some(result) = scan.take() {
                return result;
            }
            assert!(Instant::now() < until, "scan did not finish");
            std::thread::yield_now();
        }
    }

    #[test]
    fn blocked_driver_does_not_block_polling_or_start_more_workers() {
        let (entered, started) = mpsc::channel();
        let (release, blocked) = mpsc::channel();
        let (returned, requested) = mpsc::channel();
        let asker = std::thread::spawn(move || {
            let mut scan = Discovery::default();
            assert!(scan
                .start(move || {
                    entered.send(()).unwrap();
                    blocked.recv().unwrap();
                    42
                })
                .unwrap());
            returned.send(scan).unwrap();
        });
        started.recv_timeout(Duration::from_secs(2)).unwrap();
        let returned = requested.recv_timeout(Duration::from_secs(2));
        if returned.is_err() {
            release.send(()).unwrap();
            asker.join().unwrap();
            panic!("requesting discovery waited for the driver");
        }
        let mut scan = returned.unwrap();
        asker.join().unwrap();
        // The driver is still blocked: the show can keep polling and asking.
        for _ in 0..100 {
            assert!(scan.take().is_none());
            assert!(!scan
                .start(|| panic!("a second driver scan started"))
                .unwrap());
        }
        release.send(()).unwrap();
        assert_eq!(completed(&mut scan), Ok(42));
        assert!(scan.start(|| 43).unwrap());
        assert_eq!(completed(&mut scan), Ok(43));
    }

    #[test]
    fn worker_disconnect_allows_a_later_retry() {
        let (send, reply) = mpsc::channel::<u32>();
        let mut scan = Discovery {
            reply: Some(reply),
            started: Some(Instant::now()),
            ..Discovery::default()
        };
        drop(send);
        assert_eq!(scan.take(), Some(Err(())));
        assert!(scan.start(|| 7).unwrap());
        assert_eq!(completed(&mut scan), Ok(7));
    }

    /// A driver that never returns must not end camera rediscovery for the
    /// rest of the show, silently: the stall is reported and a new worker
    /// may start, a bounded number of times.
    #[test]
    fn a_driver_that_never_returns_is_reported_and_replaced_a_bounded_number_of_times() {
        let after = Duration::from_secs(15);
        let start = Instant::now();
        let mut scan = Discovery::<u32>::default();
        let mut releases = Vec::new();
        let blocked_worker = |releases: &mut Vec<mpsc::Sender<()>>| {
            let (release, blocked) = mpsc::channel::<()>();
            releases.push(release);
            move || {
                let _ = blocked.recv();
                0
            }
        };
        let mut now = start;
        for _ in 0..MOST_ABANDONED {
            assert!(scan.start_at(now, blocked_worker(&mut releases)).unwrap());
            assert_eq!(scan.stalled(now + after / 2, after), None, "not yet");
            assert!(!scan.start_at(now, || 1).unwrap(), "still one at a time");
            now += after;
            assert_eq!(scan.stalled(now, after), Some(Stall::Abandoned));
            assert!(scan.take().is_none(), "nothing left to wait for");
        }
        // The last allowed worker also hangs: reported once, and kept.
        assert!(scan.start_at(now, blocked_worker(&mut releases)).unwrap());
        now += after;
        assert_eq!(scan.stalled(now, after), Some(Stall::GaveUp));
        assert_eq!(scan.stalled(now + after, after), None, "reported once");
        assert!(!scan.start_at(now, || 1).unwrap(), "no more threads leak");
        // Should that driver come back after all, discovery carries on.
        releases.pop().unwrap().send(()).unwrap();
        assert_eq!(completed(&mut scan), Ok(0));
        assert!(scan.start(|| 5).unwrap());
        assert_eq!(completed(&mut scan), Ok(5));
        for release in releases {
            let _ = release.send(());
        }
    }

    #[test]
    fn a_scan_that_finishes_in_time_is_never_reported() {
        let mut scan = Discovery::default();
        let now = Instant::now();
        assert!(scan.start_at(now, || 9).unwrap());
        assert_eq!(completed(&mut scan), Ok(9));
        assert_eq!(
            scan.stalled(now + Duration::from_secs(60), Duration::from_secs(15)),
            None
        );
    }

    #[test]
    fn dropping_the_manager_does_not_wait_for_a_driver() {
        let (release, blocked) = mpsc::channel();
        let (finished, done) = mpsc::channel();
        let mut scan = Discovery::default();
        scan.start(move || {
            blocked.recv().unwrap();
            finished.send(()).unwrap();
        })
        .unwrap();
        let (dropped, drop_done) = mpsc::channel();
        let dropping = std::thread::spawn(move || {
            drop(scan);
            dropped.send(()).unwrap();
        });
        let dropped = drop_done.recv_timeout(Duration::from_secs(2));
        release.send(()).unwrap();
        done.recv_timeout(Duration::from_secs(2)).unwrap();
        dropping.join().unwrap();
        assert!(dropped.is_ok(), "dropping discovery waited for the driver");
    }
}
