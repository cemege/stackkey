use std::{
    io, thread,
    time::{Duration, Instant},
};

use stackkey_core::{Answer, Mailbox, Request, StoreError};
use thiserror::Error;

use crate::{Computer, app::Window};

/// Time between two looks for the answer.
const POLL: Duration = Duration::from_millis(50);

/// An app that runs takes a request in less than this time.
const RUNNING_LIMIT: Duration = Duration::from_millis(1500);

/// The maximum time for the start of the app.
const START_LIMIT: Duration = Duration::from_secs(30);

/// The maximum time for a request that the app does immediately.
const QUICK_LIMIT: Duration = Duration::from_secs(10);

#[derive(Debug, Error)]
pub enum AskError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("cannot start StackKey ({0}). Ask the user to open it")]
    Start(#[from] io::Error),
    #[error("StackKey does not answer. Ask the user to close it and open it again")]
    NoAnswer,
}

/// Sends a request to the app and waits for its answer. Starts the app if it does not run.
/// Returns `None` if the app took the request, but did not complete it in time.
pub fn ask(
    mailbox: &Mailbox,
    request: &Request,
    limit: Duration,
    computer: &impl Computer,
) -> Result<Option<Answer>, AskError> {
    let id = mailbox.send(request)?;
    if !is_taken(mailbox, &id, RUNNING_LIMIT) {
        if let Err(error) = computer.open_app(Window::Unchanged) {
            // The app must not do the request later.
            let _ = mailbox.withdraw(&id);
            return Err(error.into());
        }
        // The app can take the request in the last moment. Then the withdrawal fails.
        if !is_taken(mailbox, &id, START_LIMIT) && mailbox.withdraw(&id) {
            return Err(AskError::NoAnswer);
        }
    }
    let mut answer = None;
    wait_until(limit, || {
        answer = mailbox.take_answer(&id);
        answer.is_some()
    });
    Ok(answer)
}

/// The same as [`ask`], for a request that the app does immediately.
pub fn ask_quickly(
    mailbox: &Mailbox,
    request: &Request,
    computer: &impl Computer,
) -> Result<Answer, AskError> {
    ask(mailbox, request, QUICK_LIMIT, computer)?.ok_or(AskError::NoAnswer)
}

fn is_taken(mailbox: &Mailbox, id: &str, limit: Duration) -> bool {
    wait_until(limit, || !mailbox.is_waiting(id))
}

/// Returns `false` if the time is over before the condition is true.
fn wait_until(limit: Duration, mut condition: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    loop {
        if condition() {
            return true;
        }
        let rest = limit.saturating_sub(start.elapsed());
        if rest.is_zero() {
            return false;
        }
        thread::sleep(POLL.min(rest));
    }
}

#[cfg(test)]
mod tests {
    use stackkey_device::{Device, LightRequest, Lights, LightsError};

    use super::*;

    /// A computer that does `start` when the app must start.
    struct Starting<F>(F);

    impl<F: Fn() -> io::Result<()>> Computer for Starting<F> {
        fn open_app(&self, window: Window) -> io::Result<()> {
            assert_eq!(window, Window::Unchanged);
            self.0()
        }

        fn lights(&self, _: LightRequest) -> Result<Lights, LightsError> {
            Err(LightsError::NotConnected)
        }

        fn keyboard(&self) -> Option<Device> {
            None
        }
    }

    #[test]
    fn the_app_starts_if_it_does_not_run() {
        let directory = tempfile::tempdir().unwrap();
        let mailbox = Mailbox::new(directory.path());
        let computer = Starting(|| {
            let (id, request) = mailbox.take_requests().remove(0);
            assert_eq!(request, Request::ShowSetup);
            mailbox.answer(&id, &Answer::Done).unwrap();
            Ok(())
        });
        let answer = ask_quickly(&mailbox, &Request::ShowSetup, &computer);
        assert_eq!(answer.unwrap(), Answer::Done);
    }

    #[test]
    fn a_request_does_not_stay_if_the_app_cannot_start() {
        let directory = tempfile::tempdir().unwrap();
        let mailbox = Mailbox::new(directory.path());
        let computer = Starting(|| Err(io::ErrorKind::NotFound.into()));
        let answer = ask_quickly(&mailbox, &Request::StopTask, &computer);
        assert!(matches!(answer, Err(AskError::Start(_))));
        assert_eq!(mailbox.take_requests(), []);
    }
}
