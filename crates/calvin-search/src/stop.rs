// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Telling a running search to stop.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};

/// A signal one thread gives and another obeys.
#[derive(Debug, Default)]
pub struct StopSignal {
    /// Checked by the search, which cannot afford to take a lock.
    given: AtomicBool,
    lock: Mutex<()>,
    changed: Condvar,
}

impl StopSignal {
    /// Gives the signal. It cannot be taken back.
    pub fn give(&self) {
        // Holding the lock means nobody can be between checking the flag and
        // starting to wait, and so miss this.
        let _guard = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        self.given.store(true, Ordering::Relaxed);
        self.changed.notify_all();
    }

    /// Whether the signal has been given.
    #[must_use]
    pub fn is_given(&self) -> bool {
        self.given.load(Ordering::Relaxed)
    }

    /// Sleeps until the signal is given.
    pub fn wait(&self) {
        let guard = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let _guard = self
            .changed
            .wait_while(guard, |()| !self.is_given())
            .unwrap_or_else(PoisonError::into_inner);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn waiting_ends_when_the_signal_is_given() {
        let stop = StopSignal::default();
        assert!(!stop.is_given());
        thread::scope(|scope| {
            let waiter = scope.spawn(|| stop.wait());
            stop.give();
            waiter.join().unwrap();
        });
        assert!(stop.is_given());
        // A signal already given does not need waiting for.
        stop.wait();
    }
}
