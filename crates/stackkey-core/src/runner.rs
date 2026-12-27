use std::{path::Path, time::Duration};

use thiserror::Error;

use crate::{
    Chord, MediaKey, Script, ScriptLanguage, Step, Task, ValidationError, task::web_address,
};

/// Why the operating system could not do an action.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ActionError {
    /// macOS did not give the app permission to press keys.
    #[error("no permission to press keys")]
    NoPermission,
    /// The file or folder does not exist.
    #[error("{0} does not exist")]
    NotFound(String),
    /// The app closes while the task runs.
    #[error("the app closes")]
    Closing,
    /// This computer does not have the program that runs the script.
    #[error("there is no interpreter for {0:?}")]
    NoInterpreter(ScriptLanguage),
    /// The script ended with an error code.
    #[error("the script ended with error code {0}")]
    ScriptFailed(i32),
    /// The operating system ended the script.
    #[error("the system ended the script")]
    ScriptKilled,
    /// The script did not end before its time limit, in seconds.
    #[error("the script did not end in {0} seconds")]
    ScriptTimeout(u32),
    /// The user stopped the task.
    #[error("the user stopped the task")]
    Stopped,
    /// The operating system gave its own message.
    #[error("{0}")]
    System(String),
}

/// The actions that a task gets from the operating system.
pub trait Executor {
    /// Presses and releases a shortcut.
    ///
    /// # Errors
    ///
    /// Returns an error if the system does not accept the keys.
    fn shortcut(&mut self, chord: &Chord) -> Result<(), ActionError>;
    /// Types text into the active window.
    ///
    /// # Errors
    ///
    /// Returns an error if the system does not accept the text.
    fn type_text(&mut self, text: &str) -> Result<(), ActionError>;
    /// Presses a media key.
    ///
    /// # Errors
    ///
    /// Returns an error if the system does not accept the key.
    fn media(&mut self, key: MediaKey) -> Result<(), ActionError>;
    /// Opens a web page.
    ///
    /// # Errors
    ///
    /// Returns an error if the browser does not start.
    fn open_url(&mut self, url: &str) -> Result<(), ActionError>;
    /// Opens an app, a file or a folder.
    ///
    /// # Errors
    ///
    /// Returns an error if the item does not open.
    fn open_path(&mut self, path: &Path) -> Result<(), ActionError>;
    /// Starts a program. Does not wait for its end.
    ///
    /// # Errors
    ///
    /// Returns an error if the program does not start.
    fn run_program(&mut self, program: &Path, args: &[String]) -> Result<(), ActionError>;
    /// Runs a script and waits for its end.
    ///
    /// # Errors
    ///
    /// Returns an error if the script does not start, fails, uses all its time
    /// or is stopped.
    fn run_script(&mut self, script: &Script) -> Result<(), ActionError>;
    /// Waits before the next step.
    ///
    /// # Errors
    ///
    /// Returns an error if the user stops the task.
    fn wait(&mut self, duration: Duration) -> Result<(), ActionError>;
    /// Tells if the user stopped the task. Then the subsequent steps do not run.
    fn is_stopped(&self) -> bool;
}

/// Why a task stopped.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum StepError {
    /// The task does not obey a rule. No step ran.
    #[error(transparent)]
    Invalid(#[from] ValidationError),
    /// A step failed. The subsequent steps did not run.
    #[error("step {number} failed: {error}")]
    Failed {
        /// Position of the step. The first step is 1.
        number: usize,
        /// The cause of the failure.
        error: ActionError,
    },
}

/// Runs the steps of `task` in sequence. Stops at the first failure.
///
/// This function always validates the task first. Thus no caller can go around
/// the rules.
///
/// # Errors
///
/// Returns an error if the task does not obey a rule or a step fails.
pub fn run_task(task: &Task, executor: &mut impl Executor) -> Result<(), StepError> {
    task.validate()?;
    for (index, step) in task.steps.iter().enumerate() {
        let result = match step {
            _ if executor.is_stopped() => Err(ActionError::Stopped),
            Step::Shortcut { chord } => executor.shortcut(chord),
            Step::TypeText { text } => executor.type_text(text),
            Step::Media { key } => executor.media(*key),
            Step::OpenUrl { url } => match web_address(url) {
                Ok(url) => executor.open_url(url.as_str()),
                Err(problem) => {
                    return Err(ValidationError::Step {
                        number: index + 1,
                        problem,
                    }
                    .into());
                }
            },
            Step::OpenPath { path } => executor.open_path(Path::new(path)),
            Step::RunProgram { program, args } => executor.run_program(Path::new(program), args),
            Step::RunScript(script) => executor.run_script(script),
            Step::Wait { ms } => executor.wait(Duration::from_millis(u64::from(*ms))),
        };
        result.map_err(|error| StepError::Failed {
            number: index + 1,
            error,
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        log: Vec<String>,
        fail_on_url: bool,
        stop_after: Option<usize>,
    }

    impl Recorder {
        #[expect(clippy::unnecessary_wraps, reason = "matches the trait's return type")]
        fn note(&mut self, entry: String) -> Result<(), ActionError> {
            self.log.push(entry);
            Ok(())
        }
    }

    impl Executor for Recorder {
        fn shortcut(&mut self, chord: &Chord) -> Result<(), ActionError> {
            self.note(format!("keys {:?}", chord.key))
        }
        fn type_text(&mut self, text: &str) -> Result<(), ActionError> {
            self.note(format!("text {text}"))
        }
        fn media(&mut self, key: MediaKey) -> Result<(), ActionError> {
            self.note(format!("media {key:?}"))
        }
        fn open_url(&mut self, url: &str) -> Result<(), ActionError> {
            if self.fail_on_url {
                return Err(ActionError::System("no browser".into()));
            }
            self.note(format!("url {url}"))
        }
        fn open_path(&mut self, path: &Path) -> Result<(), ActionError> {
            self.note(format!("path {}", path.display()))
        }
        fn run_program(&mut self, program: &Path, args: &[String]) -> Result<(), ActionError> {
            self.note(format!("run {} {args:?}", program.display()))
        }
        fn run_script(&mut self, script: &Script) -> Result<(), ActionError> {
            self.note(format!("script {}", script.source))
        }
        fn wait(&mut self, duration: Duration) -> Result<(), ActionError> {
            self.note(format!("wait {duration:?}"))
        }
        fn is_stopped(&self) -> bool {
            self.stop_after == Some(self.log.len())
        }
    }

    fn task(steps: Vec<Step>) -> Task {
        Task {
            name: "Test".into(),
            steps,
        }
    }

    fn text(text: &str) -> Step {
        Step::TypeText { text: text.into() }
    }

    fn url(url: &str) -> Step {
        Step::OpenUrl { url: url.into() }
    }

    #[test]
    fn steps_run_in_order() {
        let mut recorder = Recorder::default();
        let task = task(vec![
            url("https://a.b"),
            Step::Wait { ms: 250 },
            text("x"),
            Step::RunScript(Script {
                language: ScriptLanguage::Python,
                source: "print(1)".into(),
                timeout_seconds: 1,
            }),
            Step::Media {
                key: MediaKey::Mute,
            },
        ]);
        run_task(&task, &mut recorder).unwrap();
        assert_eq!(
            recorder.log,
            [
                "url https://a.b/",
                "wait 250ms",
                "text x",
                "script print(1)",
                "media Mute"
            ]
        );
    }

    #[test]
    fn the_address_that_was_checked_is_the_one_opened() {
        let mut recorder = Recorder::default();
        let task = task(vec![url(" ht\ntps:a.b/x y")]);
        run_task(&task, &mut recorder).unwrap();
        assert_eq!(recorder.log, ["url https://a.b/x%20y"]);
    }

    #[test]
    fn a_failure_stops_the_rest() {
        let mut recorder = Recorder {
            fail_on_url: true,
            ..Recorder::default()
        };
        let task = task(vec![text("before"), url("https://a.b"), text("after")]);
        let error = run_task(&task, &mut recorder).unwrap_err();
        assert_eq!(error.to_string(), "step 2 failed: no browser");
        assert_eq!(recorder.log, ["text before"]);
    }

    #[test]
    fn a_stop_between_two_steps_prevents_the_rest() {
        let mut recorder = Recorder {
            stop_after: Some(1),
            ..Recorder::default()
        };
        let task = task(vec![text("before"), text("after")]);
        assert_eq!(
            run_task(&task, &mut recorder),
            Err(StepError::Failed {
                number: 2,
                error: ActionError::Stopped
            })
        );
        assert_eq!(recorder.log, ["text before"]);
    }

    #[test]
    fn nothing_runs_when_any_step_is_invalid() {
        let mut recorder = Recorder::default();
        let task = task(vec![text("before"), url("file:///x")]);
        assert!(matches!(
            run_task(&task, &mut recorder),
            Err(StepError::Invalid(_))
        ));
        assert_eq!(recorder.log, Vec::<String>::new());
    }
}
