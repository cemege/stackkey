use std::{
    io,
    sync::mpsc::{SyncSender, TrySendError, sync_channel},
    thread,
};

use serde::Serialize;
use stackkey_core::{PadKey, run_task};
use tauri::{AppHandle, Emitter as _, Manager as _};

use crate::{executor::DesktopExecutor, state::AppState};

/// Event sent to the window when a task starts or ends.
const TASK_EVENT: &str = "pad-task";

/// Presses that may wait behind a running task. More than this are dropped, so
/// hammering a key cannot build up minutes of work.
const QUEUE: usize = 4;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
enum TaskEvent {
    Started { key: PadKey },
    Done { key: PadKey },
    Failed { key: PadKey, message: String },
}

/// Runs tasks one at a time, away from the window's thread.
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
                let task = app.state::<AppState>().task(key);
                report(&app, &TaskEvent::Started { key });
                let event = match run_task(&task, &mut executor) {
                    Ok(()) => TaskEvent::Done { key },
                    Err(error) => TaskEvent::Failed {
                        key,
                        message: error.to_string(),
                    },
                };
                report(&app, &event);
            }
        })?;
        Ok(Self { queue })
    }

    /// Queues the task of `key`.
    pub fn request(&self, key: PadKey) {
        match self.queue.try_send(key) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => log::info!("queue full, press ignored"),
            Err(TrySendError::Disconnected(_)) => log::error!("task thread has stopped"),
        }
    }
}

fn report(app: &AppHandle, event: &TaskEvent) {
    if let Err(error) = app.emit(TASK_EVENT, event) {
        log::warn!("could not tell the window about a task: {error}");
    }
}
