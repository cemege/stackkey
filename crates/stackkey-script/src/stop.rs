use std::{
    sync::{Arc, Condvar, Mutex, PoisonError},
    time::Duration,
};

/// Tells a task in a different thread to stop. All clones are one signal.
#[derive(Debug, Clone, Default)]
pub struct StopSignal(Arc<(Mutex<bool>, Condvar)>);

impl StopSignal {
    /// Sets the signal.
    pub fn stop(&self) {
        self.set(true);
    }

    /// Clears the signal. Do this before a new task starts.
    pub fn clear(&self) {
        self.set(false);
    }

    /// Waits for `duration`, or until the signal is set. Returns `true` if the
    /// signal is set.
    #[must_use]
    pub fn wait(&self, duration: Duration) -> bool {
        let (stopped, changed) = &*self.0;
        let stopped = stopped.lock().unwrap_or_else(PoisonError::into_inner);
        let (stopped, _) = changed
            .wait_timeout_while(stopped, duration, |stopped| !*stopped)
            .unwrap_or_else(PoisonError::into_inner);
        *stopped
    }

    fn set(&self, value: bool) {
        let (stopped, changed) = &*self.0;
        *stopped.lock().unwrap_or_else(PoisonError::into_inner) = value;
        changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::{thread, time::Instant};

    use super::*;

    #[test]
    fn a_wait_ends_early_when_the_signal_is_set() {
        let signal = StopSignal::default();
        let other = signal.clone();
        thread::spawn(move || other.stop());
        let start = Instant::now();
        assert!(signal.wait(Duration::from_secs(30)));
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_cleared_signal_does_not_stop_the_next_task() {
        let signal = StopSignal::default();
        signal.stop();
        signal.clear();
        assert!(!signal.wait(Duration::ZERO));
    }
}
