use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

use crate::{Chord, Script};

/// The maximum sizes of a task.
#[derive(Debug, Clone, Copy)]
pub struct Limits;

impl Limits {
    /// Maximum number of steps in a task.
    pub const STEPS: usize = 20;
    /// Maximum length of a task name, in characters.
    pub const NAME: usize = 40;
    /// Maximum length of the text in one step, in characters.
    pub const TEXT: usize = 5_000;
    /// Maximum length of a wait, in milliseconds.
    pub const WAIT_MS: u32 = 60_000;
    /// Maximum number of arguments for a program.
    pub const ARGS: usize = 32;
    /// Maximum length of a script, in characters.
    pub const SCRIPT: usize = 20_000;
    /// Maximum time limit of a script, in seconds.
    pub const SCRIPT_SECONDS: u32 = 600;
}

/// A system media key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MediaKey {
    /// Play or pause.
    PlayPause,
    /// Next track.
    Next,
    /// Previous track.
    Previous,
    /// Mute or unmute.
    Mute,
    /// Volume up.
    VolumeUp,
    /// Volume down.
    VolumeDown,
}

/// One action of a task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Step {
    /// Press a keyboard shortcut.
    Shortcut {
        /// The shortcut to press.
        chord: Chord,
    },
    /// Type text into the active window.
    TypeText {
        /// The text to type.
        text: String,
    },
    /// Open a web page in the default browser.
    OpenUrl {
        /// An `http` or `https` address.
        url: String,
    },
    /// Open an app, a file or a folder. The result is the same as a double click.
    OpenPath {
        /// Absolute path of the item.
        path: String,
    },
    /// Start a program without a shell.
    RunProgram {
        /// Absolute path of the executable.
        program: String,
        /// The arguments. The program gets each one without changes.
        #[serde(default)]
        args: Vec<String>,
    },
    /// Run a script and wait for its end.
    RunScript(Script),
    /// Press a media key.
    Media {
        /// The key to press.
        key: MediaKey,
    },
    /// Wait before the next step.
    Wait {
        /// Length of the wait, in milliseconds.
        ms: u32,
    },
}

/// The work that StackKey does when you press one key of the pad.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    /// Short name that the window shows for the key.
    pub name: String,
    /// The steps, in sequence.
    pub steps: Vec<Step>,
}

/// Why a [`Task`] is not permitted.
///
/// The English messages are for logs. The app shows a translated text for each
/// variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ValidationError {
    /// The task has no name.
    #[error("the task has no name")]
    EmptyName,
    /// The task name is longer than [`Limits::NAME`].
    #[error("the task name is too long")]
    LongName,
    /// The task has more steps than [`Limits::STEPS`].
    #[error("the task has too many steps")]
    TooManySteps,
    /// One of the steps is not permitted.
    #[error("step {number}: {problem}")]
    Step {
        /// Position of the step. The first step is 1.
        number: usize,
        /// The rule that the step does not obey.
        problem: StepProblem,
    },
}

/// Why a [`Step`] is not permitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum StepProblem {
    /// There is no text to type.
    #[error("the text is empty")]
    EmptyText,
    /// The text is longer than [`Limits::TEXT`].
    #[error("the text is too long")]
    LongText,
    /// The text contains a control character other than a line break or a tab.
    #[error("the text contains a control character")]
    ControlCharacter,
    /// The text is not a web address.
    #[error("the address is not correct")]
    BadAddress,
    /// The address does not use `http` or `https`.
    #[error("the address does not use http or https")]
    AddressScheme,
    /// The path contains a null character.
    #[error("the path contains a null character")]
    BadPath,
    /// The path is empty or relative.
    #[error("the path is not absolute")]
    NoPath,
    /// The program is a batch file.
    #[error("the program is a batch file")]
    BatchFile,
    /// The program has more arguments than [`Limits::ARGS`].
    #[error("the program has too many arguments")]
    TooManyArguments,
    /// An argument contains a null character.
    #[error("an argument contains a null character")]
    BadArgument,
    /// The wait is longer than [`Limits::WAIT_MS`].
    #[error("the wait is too long")]
    LongWait,
    /// The script has no text.
    #[error("the script is empty")]
    EmptyScript,
    /// The script is longer than [`Limits::SCRIPT`].
    #[error("the script is too long")]
    LongScript,
    /// The script contains a null character.
    #[error("the script contains a null character")]
    BadScript,
    /// The time limit is zero or more than [`Limits::SCRIPT_SECONDS`].
    #[error("the time limit of the script is not in the permitted range")]
    ScriptTime,
}

impl Task {
    /// Makes sure that the task obeys all rules.
    ///
    /// # Errors
    ///
    /// Returns the first rule that the task does not obey.
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.name.trim().is_empty() {
            return Err(ValidationError::EmptyName);
        }
        if self.name.chars().count() > Limits::NAME {
            return Err(ValidationError::LongName);
        }
        if self.steps.len() > Limits::STEPS {
            return Err(ValidationError::TooManySteps);
        }
        for (index, step) in self.steps.iter().enumerate() {
            step.check().map_err(|problem| ValidationError::Step {
                number: index + 1,
                problem,
            })?;
        }
        Ok(())
    }
}

impl Step {
    fn check(&self) -> Result<(), StepProblem> {
        match self {
            Self::TypeText { text } => check_text(text),
            Self::OpenUrl { url } => web_address(url).map(drop),
            Self::OpenPath { path } => check_path(path),
            Self::RunProgram { program, args } => check_program(program, args),
            Self::RunScript(script) => script.check(),
            Self::Wait { ms } if *ms > Limits::WAIT_MS => Err(StepProblem::LongWait),
            Self::Shortcut { .. } | Self::Media { .. } | Self::Wait { .. } => Ok(()),
        }
    }
}

fn check_text(text: &str) -> Result<(), StepProblem> {
    if text.is_empty() {
        return Err(StepProblem::EmptyText);
    }
    if text.chars().count() > Limits::TEXT {
        return Err(StepProblem::LongText);
    }
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
    {
        return Err(StepProblem::ControlCharacter);
    }
    Ok(())
}

/// Reads an address. Only `http` and `https` are permitted.
///
/// The parser ignores some incorrect spaces, line breaks and slashes. Always
/// give the parsed address to the system, not the initial text. If not, the
/// system can read a different address than this check.
pub(crate) fn web_address(url: &str) -> Result<Url, StepProblem> {
    // Other schemes (file:, ms-settings:, custom protocols) can start programs.
    let parsed = Url::parse(url).map_err(|_| StepProblem::BadAddress)?;
    if matches!(parsed.scheme(), "http" | "https") {
        Ok(parsed)
    } else {
        Err(StepProblem::AddressScheme)
    }
}

fn check_path(path: &str) -> Result<(), StepProblem> {
    if path.contains('\0') {
        return Err(StepProblem::BadPath);
    }
    if Path::new(path).is_absolute() {
        Ok(())
    } else {
        Err(StepProblem::NoPath)
    }
}

fn check_program(program: &str, args: &[String]) -> Result<(), StepProblem> {
    check_path(program)?;
    // Windows gives batch files to cmd.exe. The std::process documentation says
    // that there is no safe method to escape arguments for cmd.exe.
    let is_batch = Path::new(program)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("bat") || ext.eq_ignore_ascii_case("cmd"));
    if is_batch {
        return Err(StepProblem::BatchFile);
    }
    if args.len() > Limits::ARGS {
        return Err(StepProblem::TooManyArguments);
    }
    if args.iter().any(|arg| arg.contains('\0')) {
        return Err(StepProblem::BadArgument);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    const PROGRAM: &str = r"C:\Windows\notepad.exe";
    #[cfg(not(windows))]
    const PROGRAM: &str = "/usr/bin/true";

    fn check(step: Step) -> Result<(), ValidationError> {
        Task {
            name: "Test".into(),
            steps: vec![step],
        }
        .validate()
    }

    fn url(url: &str) -> Step {
        Step::OpenUrl { url: url.into() }
    }

    fn run(program: &str) -> Step {
        Step::RunProgram {
            program: program.into(),
            args: vec!["--flag; rm -rf".into()],
        }
    }

    #[test]
    fn only_web_addresses_are_permitted() {
        assert!(check(url("https://stackoverflow.com/?q=rust")).is_ok());
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "ms-settings:",
            "stackoverflow.com",
            "",
        ] {
            assert!(check(url(bad)).is_err(), "{bad} must not be permitted");
        }
    }

    #[test]
    fn programs_need_an_absolute_path_and_must_not_be_batch_files() {
        assert!(check(run(PROGRAM)).is_ok());
        assert!(check(run("notepad.exe")).is_err());
        assert!(check(run(&format!("{PROGRAM}.BAT"))).is_err());
        assert!(check(run(&format!("{PROGRAM}.cmd"))).is_err());
    }

    #[test]
    fn text_keeps_line_breaks_but_not_escape_codes() {
        let text = |text: &str| Step::TypeText { text: text.into() };
        assert!(check(text("Hello,\n\té日")).is_ok());
        assert!(check(text("\u{1b}[31m")).is_err());
        assert!(check(text("")).is_err());
        assert!(check(text(&"é".repeat(Limits::TEXT))).is_ok());
        assert!(check(text(&"é".repeat(Limits::TEXT + 1))).is_err());
    }

    #[test]
    fn size_limits_apply() {
        let wait = Step::Wait { ms: 1 };
        let task = |name: &str, count: usize| Task {
            name: name.into(),
            steps: vec![wait.clone(); count],
        };
        assert!(task("ok", Limits::STEPS).validate().is_ok());
        assert_eq!(
            task("ok", Limits::STEPS + 1).validate(),
            Err(ValidationError::TooManySteps)
        );
        assert_eq!(task("  ", 1).validate(), Err(ValidationError::EmptyName));
        assert_eq!(
            task(&"a".repeat(Limits::NAME + 1), 1).validate(),
            Err(ValidationError::LongName)
        );
        assert!(
            check(Step::Wait {
                ms: Limits::WAIT_MS + 1
            })
            .is_err()
        );
    }

    #[test]
    fn unknown_fields_are_not_permitted() {
        let json = r#"{"type":"openUrl","url":"https://a.b","shell":true}"#;
        assert!(serde_json::from_str::<Step>(json).is_err());
    }
}
