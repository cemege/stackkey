use std::{path::Path, time::Duration};

use thiserror::Error;

use crate::{Chord, MediaKey, Step, Task, ValidationError, task::web_address};

/// The things a task needs from the operating system.
pub trait Executor {
    /// Presses and releases a shortcut.
    ///
    /// # Errors
    ///
    /// Returns a message for the user if the keys could not be sent.
    fn shortcut(&mut self, chord: &Chord) -> Result<(), String>;
    /// Types text into the focused window.
    ///
    /// # Errors
    ///
    /// Returns a message for the user if the text could not be sent.
    fn type_text(&mut self, text: &str) -> Result<(), String>;
    /// Presses a media key.
    ///
    /// # Errors
    ///
    /// Returns a message for the user if the key could not be sent.
    fn media(&mut self, key: MediaKey) -> Result<(), String>;
    /// Opens a web page.
    ///
    /// # Errors
    ///
    /// Returns a message for the user if no browser could be started.
    fn open_url(&mut self, url: &str) -> Result<(), String>;
    /// Opens an app, file or folder.
    ///
    /// # Errors
    ///
    /// Returns a message for the user if the item could not be opened.
    fn open_path(&mut self, path: &Path) -> Result<(), String>;
    /// Starts a program without waiting for it to finish.
    ///
    /// # Errors
    ///
    /// Returns a message for the user if the program could not be started.
    fn run_program(&mut self, program: &Path, args: &[String]) -> Result<(), String>;
    /// Waits before the next step.
    fn wait(&mut self, duration: Duration);
}

/// Why a task stopped.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum StepError {
    /// The task breaks a rule, so nothing was run.
    #[error(transparent)]
    Invalid(#[from] ValidationError),
    /// A step failed. The steps after it were not run.
    #[error("{number}. adım çalışmadı: {message}")]
    Failed {
        /// Position of the step, counted from one.
        number: usize,
        /// What went wrong.
        message: String,
    },
}

/// Runs the steps of `task` in order and stops at the first failure.
///
/// The task is validated again here, so no caller can skip the rules.
///
/// # Errors
///
/// Returns an error if the task is not acceptable or a step fails.
pub fn run_task(task: &Task, executor: &mut impl Executor) -> Result<(), StepError> {
    task.validate()?;
    for (index, step) in task.steps.iter().enumerate() {
        let result = match step {
            Step::Shortcut { chord } => executor.shortcut(chord),
            Step::TypeText { text } => executor.type_text(text),
            Step::Media { key } => executor.media(*key),
            Step::OpenUrl { url } => web_address(url)
                .map_err(str::to_owned)
                .and_then(|url| executor.open_url(url.as_str())),
            Step::OpenPath { path } => executor.open_path(Path::new(path)),
            Step::RunProgram { program, args } => executor.run_program(Path::new(program), args),
            Step::Wait { ms } => {
                executor.wait(Duration::from_millis(u64::from(*ms)));
                Ok(())
            }
        };
        result.map_err(|message| StepError::Failed {
            number: index + 1,
            message,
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
    }

    impl Recorder {
        #[expect(clippy::unnecessary_wraps, reason = "matches the trait's return type")]
        fn note(&mut self, entry: String) -> Result<(), String> {
            self.log.push(entry);
            Ok(())
        }
    }

    impl Executor for Recorder {
        fn shortcut(&mut self, chord: &Chord) -> Result<(), String> {
            self.note(format!("keys {:?}", chord.key))
        }
        fn type_text(&mut self, text: &str) -> Result<(), String> {
            self.note(format!("text {text}"))
        }
        fn media(&mut self, key: MediaKey) -> Result<(), String> {
            self.note(format!("media {key:?}"))
        }
        fn open_url(&mut self, url: &str) -> Result<(), String> {
            if self.fail_on_url {
                return Err("tarayıcı yok".into());
            }
            self.note(format!("url {url}"))
        }
        fn open_path(&mut self, path: &Path) -> Result<(), String> {
            self.note(format!("path {}", path.display()))
        }
        fn run_program(&mut self, program: &Path, args: &[String]) -> Result<(), String> {
            self.note(format!("run {} {args:?}", program.display()))
        }
        fn wait(&mut self, duration: Duration) {
            self.log.push(format!("wait {duration:?}"));
        }
    }

    fn task(steps: Vec<Step>) -> Task {
        Task {
            name: "Deneme".into(),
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
            Step::Media {
                key: MediaKey::Mute,
            },
        ]);
        run_task(&task, &mut recorder).unwrap();
        assert_eq!(
            recorder.log,
            ["url https://a.b/", "wait 250ms", "text x", "media Mute"]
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
        let task = task(vec![text("önce"), url("https://a.b"), text("sonra")]);
        let error = run_task(&task, &mut recorder).unwrap_err();
        assert_eq!(error.to_string(), "2. adım çalışmadı: tarayıcı yok");
        assert_eq!(recorder.log, ["text önce"]);
    }

    #[test]
    fn nothing_runs_when_any_step_is_invalid() {
        let mut recorder = Recorder::default();
        let task = task(vec![text("önce"), url("file:///x")]);
        assert!(matches!(
            run_task(&task, &mut recorder),
            Err(StepError::Invalid(_))
        ));
        assert_eq!(recorder.log, Vec::<String>::new());
    }
}
