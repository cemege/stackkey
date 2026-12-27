use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

use crate::Chord;

/// Upper bounds that keep a task small enough to understand and to stop.
#[derive(Debug, Clone, Copy)]
pub struct Limits;

impl Limits {
    /// Most steps one task may hold.
    pub const STEPS: usize = 20;
    /// Longest task name, in characters.
    pub const NAME: usize = 40;
    /// Longest text a single step may type, in characters.
    pub const TEXT: usize = 5_000;
    /// Longest pause, in milliseconds.
    pub const WAIT_MS: u32 = 60_000;
    /// Most arguments passed to a program.
    pub const ARGS: usize = 32;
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

/// One thing a task does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Step {
    /// Presses a keyboard shortcut.
    Shortcut {
        /// The shortcut to press.
        chord: Chord,
    },
    /// Types text into the focused window.
    TypeText {
        /// The text to type.
        text: String,
    },
    /// Opens a web page in the default browser.
    OpenUrl {
        /// An `http` or `https` address.
        url: String,
    },
    /// Opens an app, file or folder the way a double click would.
    OpenPath {
        /// Absolute path of the item.
        path: String,
    },
    /// Starts a program directly, without a shell.
    RunProgram {
        /// Absolute path of the executable.
        program: String,
        /// Arguments, passed on one by one and never interpreted.
        #[serde(default)]
        args: Vec<String>,
    },
    /// Presses a media key.
    Media {
        /// The key to press.
        key: MediaKey,
    },
    /// Pauses before the next step.
    Wait {
        /// Length of the pause in milliseconds.
        ms: u32,
    },
}

/// What happens when one key of the pad is pressed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    /// Short name shown on the key.
    pub name: String,
    /// Steps, run from first to last.
    pub steps: Vec<Step>,
}

/// Why a [`Task`] was refused. The messages are shown to the user.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ValidationError {
    /// The task has no name.
    #[error("Göreve bir ad ver.")]
    EmptyName,
    /// The task name is too long.
    #[error("Görev adı en fazla {} karakter olabilir.", Limits::NAME)]
    LongName,
    /// The task has too many steps.
    #[error("Bir görevde en fazla {} adım olabilir.", Limits::STEPS)]
    TooManySteps,
    /// One of the steps is not acceptable.
    #[error("{number}. adım: {reason}")]
    Step {
        /// Position of the step, counted from one.
        number: usize,
        /// What is wrong with it.
        reason: &'static str,
    },
}

impl Task {
    /// Checks every rule a task must meet before it is stored or run.
    ///
    /// # Errors
    ///
    /// Returns the first rule that is broken.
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
            step.check().map_err(|reason| ValidationError::Step {
                number: index + 1,
                reason,
            })?;
        }
        Ok(())
    }
}

impl Step {
    fn check(&self) -> Result<(), &'static str> {
        match self {
            Self::TypeText { text } => check_text(text),
            Self::OpenUrl { url } => web_address(url).map(drop),
            Self::OpenPath { path } => check_path(path),
            Self::RunProgram { program, args } => check_program(program, args),
            Self::Wait { ms } if *ms > Limits::WAIT_MS => {
                Err("bekleme süresi en fazla 60 saniye olabilir.")
            }
            Self::Shortcut { .. } | Self::Media { .. } | Self::Wait { .. } => Ok(()),
        }
    }
}

fn check_text(text: &str) -> Result<(), &'static str> {
    if text.is_empty() {
        return Err("yazılacak metin boş.");
    }
    if text.chars().count() > Limits::TEXT {
        return Err("metin en fazla 5000 karakter olabilir.");
    }
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
    {
        return Err("metinde desteklenmeyen kontrol karakteri var.");
    }
    Ok(())
}

/// Parses an address and lets only `http` and `https` through.
///
/// Parsing forgives stray spaces, line breaks and missing slashes. The system
/// has to be given the parsed address, not the original text, or it could read
/// that text differently from the check.
pub(crate) fn web_address(url: &str) -> Result<Url, &'static str> {
    // Other schemes (file:, ms-settings:, custom protocols) can start programs,
    // so only ordinary web addresses are let through.
    let parsed = Url::parse(url).map_err(|_| "adres geçerli değil. https:// ile başlamalı.")?;
    if matches!(parsed.scheme(), "http" | "https") {
        Ok(parsed)
    } else {
        Err("yalnızca http ve https adresleri açılabilir.")
    }
}

fn check_path(path: &str) -> Result<(), &'static str> {
    if path.contains('\0') {
        return Err("dosya yolu geçersiz karakter içeriyor.");
    }
    if Path::new(path).is_absolute() {
        Ok(())
    } else {
        Err("bir dosya, klasör ya da uygulama seç.")
    }
}

fn check_program(program: &str, args: &[String]) -> Result<(), &'static str> {
    check_path(program)?;
    // The std::process docs warn that batch files go through cmd.exe, whose
    // argument parsing cannot be escaped reliably.
    let is_batch = Path::new(program)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("bat") || ext.eq_ignore_ascii_case("cmd"));
    if is_batch {
        return Err(".bat ve .cmd dosyaları için \"Uygulama veya dosya aç\" adımını kullan.");
    }
    if args.len() > Limits::ARGS {
        return Err("en fazla 32 parametre verilebilir.");
    }
    if args.iter().any(|arg| arg.contains('\0')) {
        return Err("parametre geçersiz karakter içeriyor.");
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
            name: "Deneme".into(),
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
    fn only_web_addresses_can_be_opened() {
        assert!(check(url("https://stackoverflow.com/?q=rust")).is_ok());
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "ms-settings:",
            "stackoverflow.com",
            "",
        ] {
            assert!(check(url(bad)).is_err(), "{bad} should be rejected");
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
        assert!(check(text("Selam,\n\tığüşöç")).is_ok());
        assert!(check(text("\u{1b}[31m")).is_err());
        assert!(check(text("")).is_err());
        assert!(check(text(&"ş".repeat(Limits::TEXT))).is_ok());
        assert!(check(text(&"ş".repeat(Limits::TEXT + 1))).is_err());
    }

    #[test]
    fn size_limits_are_enforced() {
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
    fn unknown_fields_are_refused() {
        let json = r#"{"type":"openUrl","url":"https://a.b","shell":true}"#;
        assert!(serde_json::from_str::<Step>(json).is_err());
    }
}
