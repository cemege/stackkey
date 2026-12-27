use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{Chord, KeyName, ModelLight, Modifier, Step, Task, ValidationError};

/// One of the three keys, from left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PadKey {
    /// The key with the Stack Overflow logo.
    Logo,
    /// The C key.
    C,
    /// The V key.
    V,
}

impl PadKey {
    /// All keys, from left to right.
    pub const ALL: [Self; 3] = [Self::Logo, Self::C, Self::V];
}

/// Writes the name that the settings file uses.
impl fmt::Display for PadKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Logo => "logo",
            Self::C => "c",
            Self::V => "v",
        })
    }
}

/// All settings of the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    version: u32,
    /// Files of the first builds do not have this field.
    #[serde(default = "default_language")]
    language: String,
    #[serde(default = "default_sound")]
    sound: bool,
    #[serde(default, rename = "modelLight")]
    model_light: ModelLight,
    logo: Task,
    c: Task,
    v: Task,
}

impl Config {
    /// Version of the file format.
    pub const VERSION: u32 = 1;

    /// Returns the task of `key`.
    #[must_use]
    pub fn task(&self, key: PadKey) -> &Task {
        match key {
            PadKey::Logo => &self.logo,
            PadKey::C => &self.c,
            PadKey::V => &self.v,
        }
    }

    /// Gives `task` to `key`.
    ///
    /// # Errors
    ///
    /// Returns an error if the task does not obey a rule. Then the old task
    /// stays.
    pub fn set_task(&mut self, key: PadKey, task: Task) -> Result<(), ValidationError> {
        task.validate()?;
        *match key {
            PadKey::Logo => &mut self.logo,
            PadKey::C => &mut self.c,
            PadKey::V => &mut self.v,
        } = task;
        Ok(())
    }

    /// Tells if the version is known and all tasks obey the rules.
    pub(crate) fn is_usable(&self) -> bool {
        self.version == Self::VERSION
            && PadKey::ALL
                .iter()
                .all(|key| self.task(*key).validate().is_ok())
    }

    /// Returns the language tag that the user selected, for example `tr`.
    #[must_use]
    pub fn language(&self) -> &str {
        &self.language
    }

    /// Sets the language tag. The core does not know which languages exist.
    pub fn set_language(&mut self, language: &str) {
        language.clone_into(&mut self.language);
    }

    /// Tells if the model makes sounds.
    #[must_use]
    pub fn sound(&self) -> bool {
        self.sound
    }

    /// Sets the sounds of the model to on or off.
    pub fn set_sound(&mut self, sound: bool) {
        self.sound = sound;
    }

    /// Returns the lights of the model.
    #[must_use]
    pub fn model_light(&self) -> ModelLight {
        self.model_light
    }

    /// Sets the lights of the model.
    pub fn set_model_light(&mut self, light: ModelLight) {
        self.model_light = light;
    }
}

fn default_language() -> String {
    "en".to_owned()
}

fn default_sound() -> bool {
    true
}

impl Default for Config {
    /// Makes the initial settings: open Stack Overflow, copy and paste.
    fn default() -> Self {
        let shortcut = |name: &str, key| Task {
            name: name.into(),
            steps: vec![Step::Shortcut {
                chord: Chord {
                    modifiers: vec![Modifier::Primary],
                    key: KeyName::Character(key),
                },
            }],
        };
        Self {
            version: Self::VERSION,
            language: default_language(),
            sound: default_sound(),
            model_light: ModelLight::default(),
            logo: Task {
                name: "Stack Overflow".into(),
                steps: vec![Step::OpenUrl {
                    url: "https://stackoverflow.com".into(),
                }],
            },
            c: shortcut("Copy", 'C'),
            v: shortcut("Paste", 'V'),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_settings_are_usable() {
        assert!(Config::default().is_usable());
    }

    #[test]
    fn a_file_of_an_older_version_gets_the_initial_settings() {
        let mut json = serde_json::to_value(Config::default()).unwrap();
        for setting in ["language", "sound", "modelLight"] {
            assert!(json.as_object_mut().unwrap().remove(setting).is_some());
        }
        let config: Config = serde_json::from_value(json).unwrap();
        assert_eq!(config, Config::default());
    }

    #[test]
    fn an_incorrect_task_does_not_replace_the_old_one() {
        let mut config = Config::default();
        let bad = Task {
            name: "Bad".into(),
            steps: vec![Step::OpenUrl {
                url: "file:///x".into(),
            }],
        };
        assert!(config.set_task(PadKey::C, bad).is_err());
        assert_eq!(config, Config::default());
    }

    #[test]
    fn tasks_go_to_the_right_key() {
        for key in PadKey::ALL {
            let mut config = Config::default();
            let task = Task {
                name: "New".into(),
                steps: vec![],
            };
            config.set_task(key, task.clone()).unwrap();
            for other in PadKey::ALL {
                assert_eq!(*config.task(other) == task, other == key);
            }
        }
    }
}
