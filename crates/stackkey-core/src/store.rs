use std::{
    fs, io,
    io::Write as _,
    path::{Path, PathBuf},
};

use serde::Serialize;
use tempfile::NamedTempFile;
use thiserror::Error;

use crate::Config;

/// Name of the settings file.
const FILE: &str = "tasks.json";
/// Name of the settings file in the first builds.
const OLD_FILE: &str = "gorevler.json";

/// Reads and writes the settings file.
#[derive(Debug, Clone)]
pub struct Store {
    path: PathBuf,
}

/// Result of [`Store::load`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadOutcome {
    /// The file was read.
    Loaded(Config),
    /// There is no file. Use the initial settings.
    Fresh,
    /// The file is damaged and has a new name. Use the initial settings.
    Recovered {
        /// The new path of the damaged file.
        backup: PathBuf,
    },
}

/// Why it was not possible to read or write the settings.
#[derive(Debug, Error)]
pub enum StoreError {
    /// The operating system did not permit a file operation.
    #[error("cannot use the settings file: {0}")]
    Io(#[from] io::Error),
    /// It was not possible to write the settings as JSON.
    #[error("cannot write the settings: {0}")]
    Encode(#[from] serde_json::Error),
    /// The content of the file is not correct.
    #[error("the settings file is damaged; open StackKey to repair it")]
    Damaged,
}

impl Store {
    /// Uses `tasks.json` in `directory`. [`Store::save`] makes the directory.
    #[must_use]
    pub fn new(directory: &Path) -> Self {
        Self {
            path: directory.join(FILE),
        }
    }

    /// Reads the settings. Keeps a damaged file as a backup.
    ///
    /// # Errors
    ///
    /// Returns an error if it is not possible to read or rename the file.
    pub fn load(&self) -> Result<LoadOutcome, StoreError> {
        self.adopt_old_file()?;
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(LoadOutcome::Fresh);
            }
            Err(error) => return Err(error.into()),
        };
        match serde_json::from_slice::<Config>(&bytes) {
            Ok(config) if config.is_usable() => Ok(LoadOutcome::Loaded(config)),
            _ => {
                let backup = self.free_backup_path();
                fs::rename(&self.path, &backup)?;
                Ok(LoadOutcome::Recovered { backup })
            }
        }
    }

    /// Reads the settings and does not change the disk. A program that only
    /// shows the settings uses this function. Returns the initial settings if
    /// there is no file.
    ///
    /// # Errors
    ///
    /// Returns an error if it is not possible to read the file, or if the file
    /// is damaged.
    pub fn read(&self) -> Result<Config, StoreError> {
        for path in [&self.path, &self.path.with_file_name(OLD_FILE)] {
            match fs::read(path) {
                Ok(bytes) => {
                    return serde_json::from_slice::<Config>(&bytes)
                        .ok()
                        .filter(Config::is_usable)
                        .ok_or(StoreError::Damaged);
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(Config::default())
    }

    /// Writes the settings in one step. After a crash, the file is fully old or
    /// fully new.
    ///
    /// # Errors
    ///
    /// Returns an error if it is not possible to write the directory or the file.
    pub fn save(&self, config: &Config) -> Result<(), StoreError> {
        write_atomically(&self.path, config)
    }

    /// Gives the settings file of the first builds its new name.
    fn adopt_old_file(&self) -> io::Result<()> {
        if self.path.exists() {
            return Ok(());
        }
        match fs::rename(self.path.with_file_name(OLD_FILE), &self.path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    fn free_backup_path(&self) -> PathBuf {
        let mut candidate = self.path.with_extension("damaged.json");
        let mut number = 2;
        while candidate.exists() {
            candidate = self.path.with_extension(format!("damaged-{number}.json"));
            number += 1;
        }
        candidate
    }
}

/// Replaces a JSON file in one step. Makes its directory if there is none.
pub(crate) fn write_atomically(path: &Path, value: &impl Serialize) -> Result<(), StoreError> {
    let directory = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(directory)?;
    // On Unix, only the current user can read a NamedTempFile. This is
    // important, because the file contains the text of the tasks.
    let mut file = NamedTempFile::new_in(directory)?;
    serde_json::to_writer_pretty(&mut file, value)?;
    file.flush()?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PadKey, Task};

    #[test]
    fn the_first_builds_used_a_different_file_name() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::new(directory.path());
        store.save(&Config::default()).unwrap();
        let old = directory.path().join(OLD_FILE);
        fs::rename(&store.path, &old).unwrap();
        assert_eq!(
            store.load().unwrap(),
            LoadOutcome::Loaded(Config::default())
        );
        assert!(!old.exists());
    }

    #[test]
    fn settings_stay_after_a_restart() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::new(&directory.path().join("new"));
        assert_eq!(store.load().unwrap(), LoadOutcome::Fresh);

        let mut config = Config::default();
        let task = Task {
            name: "Song".into(),
            steps: vec![],
        };
        config.set_task(PadKey::V, task).unwrap();
        config.set_language("tr");
        store.save(&Config::default()).unwrap();
        store.save(&config).unwrap();
        assert_eq!(store.load().unwrap(), LoadOutcome::Loaded(config));
    }

    #[test]
    fn damaged_files_are_kept_as_separate_backups() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::new(directory.path());
        let future = serde_json::to_string(&Config::default())
            .unwrap()
            .replace("\"version\":1", "\"version\":99");
        let mut backups = Vec::new();
        for content in ["{ half", future.as_str()] {
            fs::write(&store.path, content).unwrap();
            let LoadOutcome::Recovered { backup } = store.load().unwrap() else {
                panic!("the file is damaged");
            };
            assert_eq!(fs::read_to_string(&backup).unwrap(), content);
            backups.push(backup);
        }
        assert_ne!(backups[0], backups[1]);
    }

    #[test]
    fn a_read_does_not_change_the_disk() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::new(directory.path());
        assert_eq!(store.read().unwrap(), Config::default());

        let mut config = Config::default();
        config
            .set_task(
                PadKey::V,
                Task {
                    name: "New".into(),
                    steps: vec![],
                },
            )
            .unwrap();
        store.save(&config).unwrap();
        let old = directory.path().join(OLD_FILE);
        fs::rename(&store.path, &old).unwrap();
        assert_eq!(store.read().unwrap(), config);
        assert!(old.exists() && !store.path.exists());

        fs::write(&store.path, "{ half").unwrap();
        assert!(matches!(store.read(), Err(StoreError::Damaged)));
        assert_eq!(fs::read_to_string(&store.path).unwrap(), "{ half");
    }

    #[cfg(unix)]
    #[test]
    fn the_file_is_private_to_the_user() {
        use std::os::unix::fs::PermissionsExt as _;
        let directory = tempfile::tempdir().unwrap();
        let store = Store::new(directory.path());
        store.save(&Config::default()).unwrap();
        let mode = fs::metadata(&store.path).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0);
    }
}
