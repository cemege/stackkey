use std::{collections::HashMap, fmt::Display};

use stackkey_core::{ActionError, Limits, ScriptLanguage, StepError, StepProblem, ValidationError};

/// The name and content of each file in `locales`. `build.rs` makes this list.
const FILES: &[(&str, &str)] = &include!(concat!(env!("OUT_DIR"), "/languages.rs"));

/// The app uses this language if the user did not select one. It also gives the
/// texts that a different language does not have.
const DEFAULT: &str = "en";

/// The texts of one language.
#[derive(Debug)]
pub struct Language {
    texts: HashMap<String, String>,
}

impl Language {
    /// Returns the language with the given tag. Returns English if there is no
    /// such language.
    pub fn find(tag: &str) -> Self {
        let mut texts = read(DEFAULT);
        if tag != DEFAULT {
            texts.extend(read(tag));
        }
        Self { texts }
    }

    /// The tags of all languages.
    pub fn tags() -> Vec<&'static str> {
        FILES.iter().map(|(tag, _)| *tag).collect()
    }

    pub fn exists(tag: &str) -> bool {
        FILES.iter().any(|(known, _)| *known == tag)
    }

    /// Returns the text for `key`, or `key` if there is no text.
    pub fn text<'a>(&'a self, key: &'a str) -> &'a str {
        self.texts.get(key).map_or(key, String::as_str)
    }

    /// Returns the text for `key` with a value for each `{name}` in it.
    pub fn fill(&self, key: &str, values: &[(&str, &dyn Display)]) -> String {
        let mut rest = self.text(key);
        let mut filled = String::new();
        // One pass only: a value can contain braces.
        while let Some((before, after)) = rest.split_once('{') {
            let Some((name, tail)) = after.split_once('}') else {
                break;
            };
            filled.push_str(before);
            match values.iter().find(|(known, _)| *known == name) {
                Some((_, value)) => filled.push_str(&value.to_string()),
                None => filled.extend(["{", name, "}"]),
            }
            rest = tail;
        }
        filled + rest
    }

    /// Tells the user why a task did not run fully.
    pub fn step_error(&self, error: &StepError) -> String {
        match error {
            StepError::Invalid(error) => self.validation_error(*error),
            StepError::Failed { number, error } => {
                let reason = self.action_error(error);
                self.fill(
                    "error.stepFailed",
                    &[("number", number), ("reason", &reason)],
                )
            }
        }
    }

    /// Tells the user why a task is not permitted.
    pub fn validation_error(&self, error: ValidationError) -> String {
        match error {
            ValidationError::EmptyName => self.text("error.emptyName").to_owned(),
            ValidationError::LongName => self.limit("error.longName", &Limits::NAME),
            ValidationError::TooManySteps => self.limit("error.tooManySteps", &Limits::STEPS),
            ValidationError::Step { number, problem } => {
                let reason = self.step_problem(problem);
                self.fill("error.step", &[("number", &number), ("reason", &reason)])
            }
        }
    }

    fn step_problem(&self, problem: StepProblem) -> String {
        let key = match problem {
            StepProblem::LongText => return self.limit("error.longText", &Limits::TEXT),
            StepProblem::TooManyArguments => {
                return self.limit("error.tooManyArguments", &Limits::ARGS);
            }
            StepProblem::LongWait => {
                return self.limit("error.longWait", &(Limits::WAIT_MS / 1000));
            }
            StepProblem::LongScript => return self.limit("error.longScript", &Limits::SCRIPT),
            StepProblem::ScriptTime => {
                return self.limit("error.scriptTime", &Limits::SCRIPT_SECONDS);
            }
            StepProblem::EmptyScript => "error.emptyScript",
            StepProblem::BadScript => "error.badScript",
            StepProblem::EmptyText => "error.emptyText",
            StepProblem::ControlCharacter => "error.controlCharacter",
            StepProblem::BadAddress => "error.badAddress",
            StepProblem::AddressScheme => "error.addressScheme",
            StepProblem::BadPath => "error.badPath",
            StepProblem::NoPath => "error.noPath",
            StepProblem::BatchFile => "error.batchFile",
            StepProblem::BadArgument => "error.badArgument",
        };
        self.text(key).to_owned()
    }

    fn action_error(&self, error: &ActionError) -> String {
        match error {
            ActionError::NoPermission => self.text("error.noPermission").to_owned(),
            ActionError::NotFound(path) => self.fill("error.notFound", &[("path", path)]),
            ActionError::Closing => self.text("error.closing").to_owned(),
            ActionError::NoInterpreter(language) => {
                let language = self.text(match language {
                    ScriptLanguage::PowerShell => "script.powershell",
                    ScriptLanguage::Shell => "script.shell",
                    ScriptLanguage::AppleScript => "script.applescript",
                    ScriptLanguage::Python => "script.python",
                });
                self.fill("error.noInterpreter", &[("language", &language)])
            }
            ActionError::ScriptFailed(code) => self.fill("error.scriptFailed", &[("code", code)]),
            ActionError::ScriptKilled => self.text("error.scriptKilled").to_owned(),
            ActionError::ScriptTimeout(limit) => self.limit("error.scriptTimeout", limit),
            ActionError::Stopped => self.text("error.stopped").to_owned(),
            // The operating system usually translates its own messages.
            ActionError::System(message) => message.clone(),
        }
    }

    fn limit(&self, key: &str, limit: &dyn Display) -> String {
        self.fill(key, &[("limit", limit)])
    }
}

/// Reads one language file. A file with an error gives no texts, thus the app
/// shows English. The tests below find such a file before a release.
fn read(tag: &str) -> HashMap<String, String> {
    FILES
        .iter()
        .find(|(known, _)| *known == tag)
        .and_then(|(_, json)| serde_json::from_str(json).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn placeholders(text: &str) -> BTreeSet<&str> {
        text.split('{')
            .skip(1)
            .filter_map(|part| Some(part.split_once('}')?.0))
            .collect()
    }

    #[test]
    fn each_language_has_the_same_keys_and_placeholders_as_english() {
        let english = read(DEFAULT);
        assert!(!english.is_empty());
        let keys: BTreeSet<_> = english.keys().collect();
        for (tag, json) in FILES {
            let texts: HashMap<String, String> = serde_json::from_str(json).unwrap();
            assert_eq!(texts.keys().collect::<BTreeSet<_>>(), keys, "{tag}.json");
            for (key, text) in &texts {
                assert!(!text.trim().is_empty(), "{tag}.json: {key} is empty");
                assert_eq!(
                    placeholders(text),
                    placeholders(&english[key]),
                    "{tag}.json: {key}"
                );
            }
        }
    }

    #[test]
    fn each_error_has_a_text() {
        let language = Language::find(DEFAULT);
        let problems = [
            StepProblem::EmptyText,
            StepProblem::LongText,
            StepProblem::ControlCharacter,
            StepProblem::BadAddress,
            StepProblem::AddressScheme,
            StepProblem::BadPath,
            StepProblem::NoPath,
            StepProblem::BatchFile,
            StepProblem::TooManyArguments,
            StepProblem::BadArgument,
            StepProblem::LongWait,
            StepProblem::EmptyScript,
            StepProblem::LongScript,
            StepProblem::BadScript,
            StepProblem::ScriptTime,
        ]
        .map(|problem| ValidationError::Step { number: 3, problem });
        let others = [
            ValidationError::EmptyName,
            ValidationError::LongName,
            ValidationError::TooManySteps,
        ];
        let failures = [
            ActionError::NoPermission,
            ActionError::NotFound("x".into()),
            ActionError::Closing,
            ActionError::ScriptFailed(1),
            ActionError::ScriptKilled,
            ActionError::ScriptTimeout(60),
            ActionError::Stopped,
        ]
        .into_iter()
        .chain(ScriptLanguage::ALL.map(ActionError::NoInterpreter))
        .map(|error| StepError::Failed { number: 3, error });
        let errors = problems
            .into_iter()
            .chain(others)
            .map(StepError::Invalid)
            .chain(failures);
        for error in errors {
            let text = language.step_error(&error);
            assert!(!text.contains("error."), "{error:?}: {text}");
            // A key without a text shows as the key, such as "script.python".
            let mut after_script = text.split("script.").skip(1);
            assert!(
                after_script.all(|rest| !rest.starts_with(char::is_alphanumeric)),
                "{error:?}: {text}"
            );
            assert!(!text.contains('{'), "{error:?}: {text}");
        }
    }

    #[test]
    fn an_error_is_in_the_selected_language() {
        let error = ValidationError::Step {
            number: 2,
            problem: StepProblem::LongWait,
        };
        assert_eq!(
            Language::find("tr").validation_error(error),
            "2. adım: Bekleme süresi en fazla 60 saniye olabilir."
        );
        assert_eq!(
            Language::find("en").validation_error(error),
            "Step 2: A wait can have a maximum of 60 seconds."
        );
    }

    #[test]
    fn an_unknown_language_is_english() {
        assert_eq!(Language::find("xx").text("tray.quit"), "Quit");
    }

    #[test]
    fn a_value_can_contain_braces() {
        let error = StepError::Failed {
            number: 1,
            error: ActionError::NotFound("/{number}/{".into()),
        };
        assert_eq!(
            Language::find("en").step_error(&error),
            "Step 1 failed: /{number}/{ does not exist."
        );
    }
}
