use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Limits, StepProblem};

/// The language of a script. It selects the program that runs the script.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScriptLanguage {
    /// PowerShell. Windows always has it.
    PowerShell,
    /// Bash. macOS always has it.
    Shell,
    /// `AppleScript`. Only macOS has it.
    AppleScript,
    /// Python 3. The user installs it.
    Python,
}

impl ScriptLanguage {
    /// All languages.
    pub const ALL: [Self; 4] = [
        Self::PowerShell,
        Self::Shell,
        Self::AppleScript,
        Self::Python,
    ];
}

/// A program that the user writes in StackKey.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Script {
    /// The language of the source.
    pub language: ScriptLanguage,
    /// The text of the script.
    pub source: String,
    /// StackKey ends the script after this time.
    #[serde(default = "default_timeout")]
    pub timeout_seconds: u32,
}

const fn default_timeout() -> u32 {
    60
}

impl Script {
    /// Returns the time limit.
    #[must_use]
    pub fn timeout(&self) -> Duration {
        Duration::from_secs(u64::from(self.timeout_seconds))
    }

    /// This check does not look for the interpreter. Thus the result is the same
    /// on all computers.
    pub(crate) fn check(&self) -> Result<(), StepProblem> {
        if self.source.trim().is_empty() {
            return Err(StepProblem::EmptyScript);
        }
        if self.source.chars().count() > Limits::SCRIPT {
            return Err(StepProblem::LongScript);
        }
        if self.source.contains('\0') {
            return Err(StepProblem::BadScript);
        }
        if !(1..=Limits::SCRIPT_SECONDS).contains(&self.timeout_seconds) {
            return Err(StepProblem::ScriptTime);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Step;

    fn script(source: &str, timeout_seconds: u32) -> Script {
        Script {
            language: ScriptLanguage::Python,
            source: source.into(),
            timeout_seconds,
        }
    }

    #[test]
    fn a_script_has_a_source_and_limits() {
        let longest = "é".repeat(Limits::SCRIPT);
        for (script, result) in [
            (script("print(1)\n\tx", 1), Ok(())),
            (script(&longest, Limits::SCRIPT_SECONDS), Ok(())),
            (script(" \n", 1), Err(StepProblem::EmptyScript)),
            (script(&(longest + "é"), 1), Err(StepProblem::LongScript)),
            (script("a\0b", 1), Err(StepProblem::BadScript)),
            (script("a", 0), Err(StepProblem::ScriptTime)),
            (
                script("a", Limits::SCRIPT_SECONDS + 1),
                Err(StepProblem::ScriptTime),
            ),
        ] {
            assert_eq!(script.check(), result);
        }
    }

    #[test]
    fn the_file_format_is_stable() {
        let json =
            r#"{"type":"runScript","language":"powershell","source":"ls","timeoutSeconds":5}"#;
        let step = Step::RunScript(Script {
            language: ScriptLanguage::PowerShell,
            source: "ls".into(),
            timeout_seconds: 5,
        });
        assert_eq!(serde_json::to_string(&step).unwrap(), json);
        assert_eq!(serde_json::from_str::<Step>(json).unwrap(), step);
        for (language, name) in ScriptLanguage::ALL.iter().zip([
            r#""powershell""#,
            r#""shell""#,
            r#""applescript""#,
            r#""python""#,
        ]) {
            assert_eq!(serde_json::to_string(language).unwrap(), name);
        }
    }

    #[test]
    fn the_time_limit_is_optional_but_other_fields_are_not_permitted() {
        let read = serde_json::from_str::<Step>;
        assert_eq!(
            read(r#"{"type":"runScript","language":"python","source":"a"}"#).unwrap(),
            Step::RunScript(script("a", 60))
        );
        assert!(
            read(r#"{"type":"runScript","language":"python","source":"a","admin":true}"#).is_err()
        );
        assert!(read(r#"{"type":"runScript","language":"perl","source":"a"}"#).is_err());
    }
}
