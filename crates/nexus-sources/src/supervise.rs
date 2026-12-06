//! Keeps a built-in source running.
//!
//! A source's body runs on a thread of its own. If it panics, or reports
//! that something it depends on has stopped (a helper thread, the session
//! bus), the signals it published are reported lost, so the strip shows
//! "—" instead of a last reading that has stopped being true, and the body
//! is run again after a wait that doubles while it keeps failing. A body
//! that returns `Ok` is done for good: the daemon no longer wants it.
//!
//! Whatever must outlive a restart (a channel the daemon holds, settings
//! it sent once) lives in the body's closure, not in the body's run.

use std::collections::HashSet;
use std::panic::{self, AssertUnwindSafe};
use std::thread;
use std::time::{Duration, Instant};

use crate::{Publish, Reading};

/// How long to wait before running a body again.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Timings {
    /// After the first failure; doubled after each one that follows soon.
    pub first: Duration,
    pub max: Duration,
    /// A run this long counts as healthy: the next failure waits `first`.
    pub healthy: Duration,
}

impl Timings {
    pub const REAL: Timings = Timings {
        first: Duration::from_secs(1),
        max: Duration::from_secs(60),
        healthy: Duration::from_secs(60),
    };
}

/// What one run of a source passes its readings to. It returns false once
/// the daemon is done with the source.
pub(crate) type Run<'a> = &'a mut dyn FnMut(Vec<Reading>) -> bool;

/// Starts `body` on a thread named after the source, and runs it again
/// whenever it panics or returns `Err`, which says why it cannot go on.
/// Returning `Ok` stops it for good.
pub(crate) fn spawn(
    name: &'static str,
    publish: impl FnMut(Publish) -> bool + Send + 'static,
    body: impl FnMut(Run<'_>) -> Result<(), String> + Send + 'static,
) {
    spawn_with(name, publish, body, Timings::REAL);
}

pub(crate) fn spawn_with(
    name: &'static str,
    publish: impl FnMut(Publish) -> bool + Send + 'static,
    body: impl FnMut(Run<'_>) -> Result<(), String> + Send + 'static,
    timings: Timings,
) {
    thread::Builder::new()
        .name(format!("{name}-source"))
        .spawn(move || supervise(name, publish, body, timings))
        .expect("spawning a thread");
}

fn supervise(
    name: &'static str,
    mut publish: impl FnMut(Publish) -> bool,
    mut body: impl FnMut(Run<'_>) -> Result<(), String>,
    timings: Timings,
) {
    // Every signal published since the last time they were reported lost.
    let mut published: HashSet<&'static str> = HashSet::new();
    let mut retry = timings.first;
    loop {
        let started = Instant::now();
        let mut wanted = true;
        let outcome = {
            let mut tracked = |readings: Vec<Reading>| {
                published.extend(readings.iter().map(|(name, _)| *name));
                wanted = publish(Publish::Readings(readings));
                wanted
            };
            // Each run builds its own state afresh. What a body's closure
            // keeps across runs (a receiver, the last settings sent) is
            // only ever replaced whole, so a panic cannot leave it half
            // changed for the next run.
            panic::catch_unwind(AssertUnwindSafe(|| body(&mut tracked)))
        };
        let why = match outcome {
            Ok(Ok(())) => return,
            Ok(Err(why)) => why,
            Err(payload) => format!("crashed ({})", message(payload.as_ref())),
        };
        if !wanted {
            return;
        }
        let lost: Vec<&'static str> = published.drain().collect();
        if !lost.is_empty() && !publish(Publish::Lost(lost)) {
            return;
        }
        if started.elapsed() >= timings.healthy {
            retry = timings.first;
        }
        eprintln!(
            "nexusd: {name}: {why}; starting again in {} s",
            retry.as_secs()
        );
        thread::sleep(retry);
        retry = (retry * 2).min(timings.max);
    }
}

/// What a panic said, when it said it with a string.
fn message(payload: &(dyn std::any::Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("no message")
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, Receiver};

    use nexus_core::signal::{Unit, Value};

    use super::*;

    const QUICK: Timings = Timings {
        first: Duration::from_millis(1),
        max: Duration::from_millis(4),
        healthy: Duration::from_secs(60),
    };
    const WAIT: Duration = Duration::from_secs(5);

    fn reading(n: f64) -> Vec<Reading> {
        vec![("test.level", Value::Number(n, Unit::None))]
    }

    /// Starts `body` and returns what it publishes.
    fn start(
        body: impl FnMut(Run<'_>) -> Result<(), String> + Send + 'static,
    ) -> Receiver<Publish> {
        let (tx, rx) = mpsc::channel();
        spawn_with("test", move |p| tx.send(p).is_ok(), body, QUICK);
        rx
    }

    fn next(rx: &Receiver<Publish>) -> Publish {
        rx.recv_timeout(WAIT).expect("the source publishes")
    }

    #[test]
    fn a_crashed_source_is_restarted_and_its_signals_are_lost_meanwhile() {
        let mut runs = 0;
        let rx = start(move |publish| {
            runs += 1;
            if !publish(reading(f64::from(runs))) {
                return Ok(());
            }
            match runs {
                1 => panic!("a reading it did not expect"),
                2 => Err("its helper stopped".into()),
                _ => Ok(()),
            }
        });
        for run in 1..=2 {
            match next(&rx) {
                Publish::Readings(r) => assert_eq!(r, reading(f64::from(run))),
                Publish::Lost(_) => panic!("run {run} should publish first"),
            }
            match next(&rx) {
                Publish::Lost(names) => assert_eq!(names, ["test.level"]),
                Publish::Readings(r) => panic!("not lost after run {run}: {r:?}"),
            }
        }
        assert!(
            matches!(next(&rx), Publish::Readings(r) if r == reading(3.0)),
            "the third run publishes"
        );
    }

    #[test]
    fn a_source_that_returns_is_not_restarted() {
        let (runs_tx, runs) = mpsc::channel();
        let rx = start(move |publish| {
            runs_tx.send(()).unwrap();
            publish(reading(1.0));
            Ok(())
        });
        assert!(matches!(next(&rx), Publish::Readings(_)));
        // The supervisor thread ends, dropping the callback and the body.
        assert!(rx.recv_timeout(WAIT).is_err(), "nothing after a return");
        assert_eq!(runs.try_iter().count(), 1, "run once");
    }

    #[test]
    fn a_source_the_daemon_is_done_with_is_not_restarted() {
        let (runs_tx, runs) = mpsc::channel();
        let (tx, rx) = mpsc::channel::<()>();
        spawn_with(
            "test",
            move |_| {
                let _ = tx.send(());
                false
            },
            move |publish| {
                runs_tx.send(()).unwrap();
                publish(reading(1.0));
                panic!("after the daemon said no more");
            },
            QUICK,
        );
        assert!(rx.recv_timeout(WAIT).is_ok());
        assert!(rx.recv_timeout(WAIT).is_err(), "no lost report, no rerun");
        assert_eq!(runs.try_iter().count(), 1);
    }

    #[test]
    fn panic_messages_are_read_from_either_kind_of_string() {
        let caught = |f: fn()| panic::catch_unwind(f).unwrap_err();
        assert_eq!(message(caught(|| panic!("plain")).as_ref()), "plain");
        assert_eq!(
            message(caught(|| panic!("formatted {}", 1)).as_ref()),
            "formatted 1"
        );
        assert_eq!(
            message(caught(|| std::panic::panic_any(7)).as_ref()),
            "no message"
        );
    }
}
