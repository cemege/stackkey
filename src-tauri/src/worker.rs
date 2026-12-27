use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{SyncSender, TrySendError, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};

use serde::Serialize;
use stackkey_core::{ActionError, PadKey, StepError, run_task};
use stackkey_script::StopSignal;
use tauri::{AppHandle, Emitter as _, Manager as _};

use crate::{
    executor::{DesktopExecutor, ScriptReport},
    state::AppState,
};

/// The window gets this event when a task starts or ends.
const TASK_EVENT: &str = "pad-task";

/// Maximum number of key presses that wait while a task runs. The app ignores
/// more presses. Thus a long sequence of tasks cannot collect.
const QUEUE: usize = 4;

/// Maximum time that the app waits for a stopped task when it closes.
const LAST_WAIT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
enum TaskEvent {
    Started {
        key: PadKey,
    },
    Done {
        key: PadKey,
        scripts: Vec<ScriptReport>,
    },
    Failed {
        key: PadKey,
        message: String,
        scripts: Vec<ScriptReport>,
    },
}

/// Runs the tasks one after the other in a background thread.
#[derive(Debug)]
pub struct Worker {
    queue: SyncSender<PadKey>,
    stop: StopSignal,
    busy: Arc<AtomicBool>,
}

impl Worker {
    /// Starts the background thread.
    pub fn start(app: AppHandle) -> io::Result<Self> {
        let (queue, requests) = sync_channel::<PadKey>(QUEUE);
        let worker = Self {
            queue,
            stop: StopSignal::default(),
            busy: Arc::default(),
        };
        let (stop, busy) = (worker.stop.clone(), Arc::clone(&worker.busy));
        thread::Builder::new().name("tasks".into()).spawn(move || {
            let mut executor = DesktopExecutor::new(app.clone(), stop.clone());
            while let Ok(key) = requests.recv() {
                stop.clear();
                busy.store(true, Ordering::SeqCst);
                let state = app.state::<AppState>();
                let task = state.task(key);
                report(&app, &TaskEvent::Started { key });
                let result = run_task(&task, &mut executor);
                let scripts = executor.take_reports();
                if was_stopped(&result) {
                    // The user wants silence: also forget the presses that wait.
                    while requests.try_recv().is_ok() {}
                }
                busy.store(false, Ordering::SeqCst);
                let event = match result {
                    Ok(()) => TaskEvent::Done { key, scripts },
                    Err(error) => TaskEvent::Failed {
                        key,
                        message: state.language().step_error(&error),
                        scripts,
                    },
                };
                report(&app, &event);
            }
        })?;
        Ok(worker)
    }

    /// Stops the task that runs now, and removes the tasks that wait.
    pub fn stop(&self) {
        self.stop.stop();
    }

    /// Stops the task and waits for its end for a short time. Without this, a
    /// script would continue without a time limit after the app closes.
    pub fn close(&self) {
        let start = Instant::now();
        while self.busy.load(Ordering::SeqCst) && start.elapsed() < LAST_WAIT {
            self.stop.stop();
            thread::sleep(Duration::from_millis(10));
        }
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

fn was_stopped(result: &Result<(), StepError>) -> bool {
    matches!(
        result,
        Err(StepError::Failed {
            error: ActionError::Stopped,
            ..
        })
    )
}

fn report(app: &AppHandle, event: &TaskEvent) {
    if let Err(error) = app.emit(TASK_EVENT, event) {
        log::warn!("cannot send the task event to the window: {error}");
    }
}
