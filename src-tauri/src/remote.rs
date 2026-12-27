//! Does the requests of the command line, which AI agents use.
//!
//! The command line writes each request to a file, the same as a proposal. Thus only the
//! programs of the same user can send one, and the app needs no network port.

use std::{io, thread, time::Duration};

use stackkey_core::{Answer, Mailbox, Request};
use tauri::{AppHandle, Emitter as _, Manager as _};

use crate::{settings, state::AppState, tray, worker::Worker};

/// The time between two looks for new requests.
const INTERVAL: Duration = Duration::from_millis(250);

/// Tells the window that a different program changed the settings.
const SETTINGS_EVENT: &str = "settings-changed";

/// Starts the background thread that looks for requests.
pub fn start(app: AppHandle, mailbox: Mailbox) -> io::Result<()> {
    thread::Builder::new()
        .name("requests".into())
        .spawn(move || {
            loop {
                for (id, request) in mailbox.take_requests() {
                    start_request(&app, &mailbox, id, request);
                }
                thread::sleep(INTERVAL);
            }
        })
        .map(drop)
}

/// A task can run for a long time, and a different request can stop it. Thus each request
/// has its own thread.
fn start_request(app: &AppHandle, mailbox: &Mailbox, id: String, request: Request) {
    let (app, mailbox) = (app.clone(), mailbox.clone());
    let thread = thread::Builder::new()
        .name("request".into())
        .spawn(move || {
            if let Err(error) = mailbox.answer(&id, &answer(&app, request)) {
                log::warn!("cannot answer a request: {error}");
            }
        });
    if let Err(error) = thread {
        log::warn!("cannot start a request: {error}");
    }
}

fn answer(app: &AppHandle, request: Request) -> Answer {
    match request {
        Request::Settings { change } => match settings::change(app, change) {
            Ok(settings) => {
                if let Err(error) = app.emit(SETTINGS_EVENT, ()) {
                    log::warn!("cannot tell the window about the settings: {error}");
                }
                Answer::Settings { settings }
            }
            Err(message) => Answer::Failed { message },
        },
        Request::RunTask { key } => match app.state::<Worker>().run(key) {
            Some(Ok(())) => Answer::Done,
            Some(Err(message)) => Answer::Failed { message },
            None => Answer::Failed {
                message: app
                    .state::<AppState>()
                    .language()
                    .text("error.notStarted")
                    .to_owned(),
            },
        },
        Request::StopTask => {
            app.state::<Worker>().stop();
            Answer::Done
        }
        Request::ShowSetup => {
            app.state::<AppState>().request_setup();
            tray::show_window(app);
            Answer::Done
        }
    }
}
