use std::{
    io,
    sync::mpsc::{SyncSender, TrySendError, sync_channel},
    thread,
};

use serde::Serialize;
use stackkey_core::{PadKey, run_task};
use tauri::{AppHandle, Emitter as _, Manager as _};

use crate::{executor::DesktopExecutor, state::AppState};

/// The window gets this event when a task starts or ends.
const TASK_EVENT: &str = "pad-task";

/// Maximum number of key presses that wait while a task runs. The app ignores
/// more presses. Thus a long sequence of tasks cannot collect.
const QUEUE: usize = 4;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
enum TaskEvent {
    Started { key: PadKey },
    Done { key: PadKey },
    Failed { key: PadKey, message: String },
}

/// Runs the tasks one after the other in a background thread.
#[derive(Debug)]
pub struct Worker {
    queue: SyncSender<PadKey>,
}

impl Worker {
    /// Starts the background thread.
    pub fn start(app: AppHandle) -> io::Result<Self> {
        let (queue, requests) = sync_channel::<PadKey>(QUEUE);
        thread::Builder::new().name("tasks".into()).spawn(move || {
            let mut executor = DesktopExecutor::new(app.clone());
            for key in requests {
                let state = app.state::<AppState>();
                let task = state.task(key);
                report(&app, &TaskEvent::Started { key });
                let event = match run_task(&task, &mut executor) {
                    Ok(()) => TaskEvent::Done { key },
                    Err(error) => TaskEvent::Failed {
                        key,
                        message: state.language().step_error(&error),
                    },
                };
                report(&app, &event);
            }
        })?;
        Ok(Self { queue })
    }

    /// Adds the task of `key` to the queue.
    pub fn request(&self, key: PadKey) {
        match self.queue.try_send(key) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                log::info!("the queue is full, the app ignores this press");
            }
            Err(TrySendError::Disconnected(_)) => log::error!("the task thread does not run"),
        }
    }
}

fn report(app: &AppHandle, event: &TaskEvent) {
    if let Err(error) = app.emit(TASK_EVENT, event) {
        log::warn!("cannot send the task event to the window: {error}");
    }
}
