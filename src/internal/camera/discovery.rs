//! A single device scan at a time; the show only polls its result.

use std::sync::mpsc::{self, Receiver, TryRecvError};

pub(super) struct Discovery<T> {
    reply: Option<Receiver<T>>,
}

impl<T> Default for Discovery<T> {
    fn default() -> Self {
        Self { reply: None }
    }
}

impl<T: Send + 'static> Discovery<T> {
    /// False when a scan is already running. A driver stuck in enumeration
    /// must not accumulate threads every time the reconnect timer expires.
    pub fn start(&mut self, scan: impl FnOnce() -> T + Send + 'static) -> std::io::Result<bool> {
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
        Ok(true)
    }

    /// No waiting, including when a worker ended without sending a result.
    pub fn take(&mut self) -> Option<Result<T, ()>> {
        match self.reply.as_ref()?.try_recv() {
            Ok(found) => {
                self.reply = None;
                Some(Ok(found))
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.reply = None;
                Some(Err(()))
            }
        }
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
        let requester = std::thread::spawn(move || {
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
            requester.join().unwrap();
            panic!("requesting discovery waited for the driver");
        }
        let mut scan = returned.unwrap();
        requester.join().unwrap();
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
        let mut scan = Discovery { reply: Some(reply) };
        drop(send);
        assert_eq!(scan.take(), Some(Err(())));
        assert!(scan.start(|| 7).unwrap());
        assert_eq!(completed(&mut scan), Ok(7));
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
        let dropper = std::thread::spawn(move || {
            drop(scan);
            dropped.send(()).unwrap();
        });
        let dropped = drop_done.recv_timeout(Duration::from_secs(2));
        release.send(()).unwrap();
        done.recv_timeout(Duration::from_secs(2)).unwrap();
        dropper.join().unwrap();
        assert!(dropped.is_ok(), "dropping discovery waited for the driver");
    }
}
