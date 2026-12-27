//! Tells the keyboard that the app runs.
//!
//! The keys start the tasks only while the keyboard gets this message. Without it, for
//! example after a crash of the app, the keyboard goes back to copy and paste by itself.

use std::{
    io,
    sync::{
        Mutex, PoisonError,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use stackkey_device::{Command, Pad};

/// The time between two messages. `APP_TIMEOUT_MS` in `firmware/keymap.c` is longer, so
/// that a late message has no effect on the keys.
const INTERVAL: Duration = Duration::from_secs(1);

/// The connection to the keyboard. The tests have a version without USB.
trait Port: Sized {
    fn open() -> Option<Self>;
    /// Returns `false` if the keyboard is disconnected.
    fn send(&self, command: Command) -> bool;
}

impl Port for Pad {
    fn open() -> Option<Self> {
        Self::open()
            .inspect_err(|error| log::debug!("cannot connect to the keyboard: {error}"))
            .ok()?
    }

    fn send(&self, command: Command) -> bool {
        self.send(command)
            .inspect_err(|error| log::info!("the keyboard disconnected: {error}"))
            .is_ok()
    }
}

/// The background thread that sends the messages.
#[derive(Debug)]
pub struct Link(Mutex<Option<(Sender<()>, JoinHandle<()>)>>);

impl Link {
    pub fn start() -> io::Result<Self> {
        let (stop, stopped) = channel();
        let thread = thread::Builder::new()
            .name("keyboard".into())
            .spawn(move || run::<Pad>(&stopped, INTERVAL))?;
        Ok(Self(Mutex::new(Some((stop, thread)))))
    }

    /// Tells the keyboard that the app closes.
    pub fn close(&self) {
        let link = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some((stop, thread)) = link {
            drop(stop);
            if thread.join().is_err() {
                log::warn!("the thread for the keyboard stopped with an error");
            }
        }
    }
}

/// Sends the messages until the other end of `stopped` is gone.
fn run<P: Port>(stopped: &Receiver<()>, interval: Duration) {
    let mut port = None;
    loop {
        port = port
            .or_else(P::open)
            .filter(|port: &P| port.send(Command::AppRuns));
        if stopped.recv_timeout(interval) != Err(RecvTimeoutError::Timeout) {
            break;
        }
    }
    if let Some(port) = port {
        port.send(Command::AppStops);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    thread_local! {
        /// The answers of the keyboard that come next, and the messages that it got.
        static ANSWERS: RefCell<Vec<Answer>> = const { RefCell::new(Vec::new()) };
        static SENT: RefCell<Vec<Command>> = const { RefCell::new(Vec::new()) };
        static STOP: RefCell<Option<Sender<()>>> = const { RefCell::new(None) };
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Answer {
        Missing,
        Opens,
        Gets,
        Disconnects,
    }
    use Answer::{Disconnects, Gets, Missing, Opens};

    /// Gets the next answer. The app closes after the last one.
    fn next() -> Answer {
        ANSWERS.with_borrow_mut(|answers| {
            let answer = answers.remove(0);
            if answers.is_empty() {
                STOP.take();
            }
            answer
        })
    }

    struct FakePad;

    impl Port for FakePad {
        fn open() -> Option<Self> {
            let answer = next();
            assert!([Missing, Opens].contains(&answer));
            (answer == Opens).then_some(Self)
        }

        fn send(&self, command: Command) -> bool {
            SENT.with_borrow_mut(|sent| sent.push(command));
            if command == Command::AppStops {
                return true;
            }
            let answer = next();
            assert!([Gets, Disconnects].contains(&answer));
            answer == Gets
        }
    }

    fn sent_after(answers: &[Answer]) -> Vec<Command> {
        let (stop, stopped) = channel();
        STOP.set(Some(stop));
        ANSWERS.set(answers.to_vec());
        run::<FakePad>(&stopped, Duration::ZERO);
        assert_eq!(ANSWERS.take(), []);
        SENT.take()
    }

    #[test]
    fn the_keyboard_gets_messages_until_the_app_closes() {
        use Command::{AppRuns, AppStops};
        let sent = sent_after(&[Opens, Gets, Gets, Gets]);
        assert_eq!(sent, [AppRuns, AppRuns, AppRuns, AppStops]);
    }

    #[test]
    fn the_app_finds_a_keyboard_that_connects_later_or_again() {
        use Command::{AppRuns, AppStops};
        let sent = sent_after(&[Missing, Missing, Opens, Gets, Disconnects, Opens, Gets]);
        assert_eq!(sent, [AppRuns, AppRuns, AppRuns, AppStops]);
    }

    #[test]
    fn a_disconnected_keyboard_gets_no_last_message() {
        assert_eq!(sent_after(&[Missing]), []);
        assert_eq!(sent_after(&[Opens, Disconnects]), [Command::AppRuns]);
    }

    #[test]
    fn the_keyboard_waits_longer_than_the_time_between_two_messages() {
        let keymap = include_str!("../../firmware/keymap.c");
        let (_, rest) = keymap.split_once("#define APP_TIMEOUT_MS ").unwrap();
        let timeout: u128 = rest.lines().next().unwrap().trim().parse().unwrap();
        assert!(timeout >= 3 * INTERVAL.as_millis());
    }
}
