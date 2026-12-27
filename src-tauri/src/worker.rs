use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Sender, SyncSender, TrySendError, channel, sync_channel},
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

/// Does the work of the task thread. The tests have a version that does not
/// use the operating system.
trait Host: Send + 'static {
    /// Runs the task of `key`.
    fn run(&mut self, key: PadKey) -> Result<(), StepError>;
    /// Gets the result after the worker is ready for the next key press. Returns the same
    /// result with a text for the user.
    fn finish(&mut self, key: PadKey, result: Result<(), StepError>) -> TaskResult;
}

/// How a task ended. The error is a text in the language of the user.
type TaskResult = Result<(), String>;

/// A key press that waits for its task.
struct Press {
    key: PadKey,
    /// Gets the result, if somebody waits for it.
    reply: Option<Sender<TaskResult>>,
}

/// Runs the saved tasks and tells the window about them.
struct Desktop {
    app: AppHandle,
    executor: DesktopExecutor,
}

impl Host for Desktop {
    fn run(&mut self, key: PadKey) -> Result<(), StepError> {
        let task = self.app.state::<AppState>().task(key);
        report(&self.app, &TaskEvent::Started { key });
        run_task(&task, &mut self.executor)
    }

    fn finish(&mut self, key: PadKey, result: Result<(), StepError>) -> TaskResult {
        let scripts = self.executor.take_reports();
        let result =
            result.map_err(|error| self.app.state::<AppState>().language().step_error(&error));
        let event = match result.clone() {
            Ok(()) => TaskEvent::Done { key, scripts },
            Err(message) => TaskEvent::Failed {
                key,
                message,
                scripts,
            },
        };
        report(&self.app, &event);
        result
    }
}

/// Runs the tasks one after the other in a background thread.
#[derive(Debug)]
pub struct Worker {
    queue: SyncSender<Press>,
    stop: StopSignal,
    busy: Arc<AtomicBool>,
}

impl Worker {
    /// Starts the background thread.
    pub fn start(app: AppHandle) -> io::Result<Self> {
        Self::with_host(|stop| Desktop {
            executor: DesktopExecutor::new(app.clone(), stop),
            app,
        })
    }

    fn with_host<H: Host>(host: impl FnOnce(StopSignal) -> H) -> io::Result<Self> {
        let (queue, requests) = sync_channel::<Press>(QUEUE);
        let worker = Self {
            queue,
            stop: StopSignal::default(),
            busy: Arc::default(),
        };
        let (stop, busy) = (worker.stop.clone(), Arc::clone(&worker.busy));
        let mut host = host(stop.clone());
        thread::Builder::new().name("tasks".into()).spawn(move || {
            while let Ok(Press { key, reply }) = requests.recv() {
                stop.clear();
                busy.store(true, Ordering::SeqCst);
                let result = host.run(key);
                if was_stopped(&result) {
                    // The user wants silence: also forget the presses that wait.
                    while requests.try_recv().is_ok() {}
                }
                busy.store(false, Ordering::SeqCst);
                let result = host.finish(key, result);
                if let Some(reply) = reply {
                    // Nobody waits for the result if the app closes.
                    let _ = reply.send(result);
                }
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
        self.add(Press { key, reply: None });
    }

    /// Runs the task of `key` and waits for its end. Returns `None` if the task did not
    /// start, because the queue was full or a stop removed it.
    pub fn run(&self, key: PadKey) -> Option<TaskResult> {
        let (reply, result) = channel();
        let reply = Some(reply);
        self.add(Press { key, reply });
        result.recv().ok()
    }

    fn add(&self, press: Press) {
        match self.queue.try_send(press) {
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

#[cfg(test)]
mod tests {
    use std::sync::mpsc::Receiver;

    use serde_json::json;

    use super::*;

    const LIMIT: Duration = Duration::from_secs(10);

    /// Each task runs until the test ends it or the worker stops it.
    struct FakeHost {
        stop: StopSignal,
        started: Sender<PadKey>,
        end: Receiver<()>,
        finished: Sender<(PadKey, bool)>,
    }

    impl Host for FakeHost {
        fn run(&mut self, key: PadKey) -> Result<(), StepError> {
            self.started.send(key).unwrap();
            while self.end.try_recv().is_err() {
                if self.stop.wait(Duration::from_millis(1)) {
                    return Err(StepError::Failed {
                        number: 1,
                        error: ActionError::Stopped,
                    });
                }
            }
            Ok(())
        }

        fn finish(&mut self, key: PadKey, result: Result<(), StepError>) -> TaskResult {
            // There is no receiver when the test is complete.
            let _ = self.finished.send((key, result.is_ok()));
            result.map_err(|error| error.to_string())
        }
    }

    struct Test {
        worker: Worker,
        started: Receiver<PadKey>,
        end: Sender<()>,
        finished: Receiver<(PadKey, bool)>,
    }

    impl Test {
        /// Starts a worker that runs the task of the logo key.
        fn new() -> Self {
            let (started_sender, started) = channel();
            let (end, end_receiver) = channel();
            let (finished_sender, finished) = channel();
            let worker = Worker::with_host(|stop| FakeHost {
                stop,
                started: started_sender,
                end: end_receiver,
                finished: finished_sender,
            })
            .unwrap();
            worker.request(PadKey::Logo);
            assert_eq!(started.recv_timeout(LIMIT), Ok(PadKey::Logo));
            Self {
                worker,
                started,
                end,
                finished,
            }
        }

        fn next_result(&self) -> (PadKey, bool) {
            self.finished.recv_timeout(LIMIT).unwrap()
        }
    }

    #[test]
    fn tasks_run_in_sequence_and_a_full_queue_ignores_more_presses() {
        let test = Test::new();
        let waiting = [PadKey::C, PadKey::V, PadKey::V, PadKey::C];
        assert_eq!(waiting.len(), QUEUE);
        for key in waiting {
            test.worker.request(key);
        }
        test.worker.request(PadKey::Logo);
        assert!(test.started.try_recv().is_err());

        for key in [PadKey::Logo].into_iter().chain(waiting) {
            test.end.send(()).unwrap();
            assert_eq!(test.next_result(), (key, true));
        }
        // The next task is this one and not the press that was too much.
        test.worker.request(PadKey::V);
        test.end.send(()).unwrap();
        assert_eq!(test.next_result(), (PadKey::V, true));
    }

    #[test]
    fn a_stop_removes_the_tasks_that_wait_but_not_the_later_ones() {
        let test = Test::new();
        test.worker.request(PadKey::C);
        test.worker.request(PadKey::C);
        test.worker.stop();
        assert_eq!(test.next_result(), (PadKey::Logo, false));

        test.worker.request(PadKey::V);
        test.end.send(()).unwrap();
        assert_eq!(test.next_result(), (PadKey::V, true));
    }

    #[test]
    fn a_program_can_wait_for_the_end_of_a_task() {
        let test = Test::new();
        thread::scope(|scope| {
            let run = scope.spawn(|| test.worker.run(PadKey::C));
            // The first task ends, and then the task of the program.
            test.end.send(()).unwrap();
            assert_eq!(test.started.recv_timeout(LIMIT), Ok(PadKey::C));
            test.end.send(()).unwrap();
            assert_eq!(run.join().unwrap(), Some(Ok(())));

            let run = scope.spawn(|| test.worker.run(PadKey::V));
            assert_eq!(test.started.recv_timeout(LIMIT), Ok(PadKey::V));
            test.worker.stop();
            assert!(matches!(run.join().unwrap(), Some(Err(_))));
        });
    }

    #[test]
    fn a_program_knows_that_its_task_did_not_start() {
        let test = Test::new();
        for _ in 0..QUEUE {
            test.worker.request(PadKey::C);
        }
        assert_eq!(test.worker.run(PadKey::V), None);
    }

    #[test]
    fn close_stops_the_task_and_waits_for_its_end() {
        let test = Test::new();
        test.worker.close();
        assert!(!test.worker.busy.load(Ordering::SeqCst));
        assert_eq!(test.next_result(), (PadKey::Logo, false));
    }

    /// The type `TaskEvent` in `ui/src/types.ts` has the same fields.
    #[test]
    fn the_window_gets_the_fields_that_it_reads() {
        let key = PadKey::Logo;
        let scripts = vec![ScriptReport::default()];
        let report = json!({ "stdout": "", "stderr": "", "cut": false });
        let failed = TaskEvent::Failed {
            key,
            message: "a".into(),
            scripts: scripts.clone(),
        };
        for (event, expected) in [
            (
                TaskEvent::Started { key },
                json!({ "status": "started", "key": "logo" }),
            ),
            (
                TaskEvent::Done { key, scripts },
                json!({ "status": "done", "key": "logo", "scripts": [report] }),
            ),
            (
                failed,
                json!({ "status": "failed", "key": "logo", "message": "a", "scripts": [report] }),
            ),
        ] {
            assert_eq!(serde_json::to_value(event).unwrap(), expected);
        }
    }
}
