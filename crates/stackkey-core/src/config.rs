use serde::{Deserialize, Serialize};

use crate::{Chord, KeyName, Modifier, Step, Task, ValidationError};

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

/// Everything the user has set up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    version: u32,
    logo: Task,
    c: Task,
    v: Task,
}

impl Config {
    /// File format version written by this release.
    pub const VERSION: u32 = 1;

    /// Returns the task assigned to `key`.
    #[must_use]
    pub fn task(&self, key: PadKey) -> &Task {
        match key {
            PadKey::Logo => &self.logo,
            PadKey::C => &self.c,
            PadKey::V => &self.v,
        }
    }

    /// Assigns `task` to `key`.
    ///
    /// # Errors
    ///
    /// Returns an error, and changes nothing, if the task breaks a rule.
    pub fn set_task(&mut self, key: PadKey, task: Task) -> Result<(), ValidationError> {
        task.validate()?;
        *match key {
            PadKey::Logo => &mut self.logo,
            PadKey::C => &mut self.c,
            PadKey::V => &mut self.v,
        } = task;
        Ok(())
    }

    /// Whether the version is known and every task is acceptable.
    pub(crate) fn is_usable(&self) -> bool {
        self.version == Self::VERSION
            && PadKey::ALL
                .iter()
                .all(|key| self.task(*key).validate().is_ok())
    }
}

impl Default for Config {
    /// What the keycaps promise: Stack Overflow, copy and paste.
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
            logo: Task {
                name: "Stack Overflow".into(),
                steps: vec![Step::OpenUrl {
                    url: "https://stackoverflow.com".into(),
                }],
            },
            c: shortcut("Kopyala", 'C'),
            v: shortcut("Yapıştır", 'V'),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_usable() {
        assert!(Config::default().is_usable());
    }

    #[test]
    fn a_refused_task_leaves_the_old_one_in_place() {
        let mut config = Config::default();
        let bad = Task {
            name: "Kötü".into(),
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
                name: "Yeni".into(),
                steps: vec![],
            };
            config.set_task(key, task.clone()).unwrap();
            for other in PadKey::ALL {
                assert_eq!(*config.task(other) == task, other == key);
            }
        }
    }
}
