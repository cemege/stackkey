use std::{
    fs, io,
    io::Write as _,
    path::{Path, PathBuf},
};

use tempfile::NamedTempFile;
use thiserror::Error;

use crate::Config;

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
    /// There was no file yet, so the defaults apply.
    Fresh(Config),
    /// The file could not be understood. It was moved aside and the defaults
    /// apply.
    Recovered {
        /// The defaults.
        config: Config,
        /// Where the unreadable file is now.
        backup: PathBuf,
    },
}

/// Why the settings could not be read or written.
#[derive(Debug, Error)]
pub enum StoreError {
    /// The operating system refused a file operation.
    #[error("ayar dosyasına erişilemedi: {0}")]
    Io(#[from] io::Error),
    /// The settings could not be encoded.
    #[error("ayarlar yazılamadı: {0}")]
    Encode(#[from] serde_json::Error),
}

impl Store {
    /// Uses `gorevler.json` inside `directory`, which is created when needed.
    #[must_use]
    pub fn new(directory: &Path) -> Self {
        Self {
            path: directory.join("gorevler.json"),
        }
    }

    /// Reads the settings. A damaged file is kept as a backup, never deleted.
    ///
    /// # Errors
    ///
    /// Returns an error if the file exists but cannot be read or moved aside.
    pub fn load(&self) -> Result<LoadOutcome, StoreError> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(LoadOutcome::Fresh(Config::default()));
            }
            Err(error) => return Err(error.into()),
        };
        match serde_json::from_slice::<Config>(&bytes) {
            Ok(config) if config.is_usable() => Ok(LoadOutcome::Loaded(config)),
            _ => {
                let backup = self.free_backup_path();
                fs::rename(&self.path, &backup)?;
                Ok(LoadOutcome::Recovered {
                    config: Config::default(),
                    backup,
                })
            }
        }
    }

    /// Writes the settings in one step: a crash leaves either the old file or
    /// the new one, never half of each.
    ///
    /// # Errors
    ///
    /// Returns an error if the directory or file cannot be written.
    pub fn save(&self, config: &Config) -> Result<(), StoreError> {
        let directory = self.path.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(directory)?;
        // NamedTempFile is readable only by the current user on Unix, which
        // matters because typed text is stored as is.
        let mut file = NamedTempFile::new_in(directory)?;
        serde_json::to_writer_pretty(&mut file, config)?;
        file.flush()?;
        file.as_file().sync_all()?;
        file.persist(&self.path).map_err(|error| error.error)?;
        Ok(())
    }

    fn free_backup_path(&self) -> PathBuf {
        let mut candidate = self.path.with_extension("bozuk.json");
        let mut number = 2;
        while candidate.exists() {
            candidate = self.path.with_extension(format!("bozuk-{number}.json"));
            number += 1;
        }
        candidate
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PadKey, Task};

    #[test]
    fn settings_survive_a_restart() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::new(&directory.path().join("yeni"));
        assert_eq!(store.load().unwrap(), LoadOutcome::Fresh(Config::default()));

        let mut config = Config::default();
        let task = Task {
            name: "Şarkı".into(),
            steps: vec![],
        };
        config.set_task(PadKey::V, task).unwrap();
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
        for content in ["{ yarım", future.as_str()] {
            fs::write(&store.path, content).unwrap();
            let LoadOutcome::Recovered { config, backup } = store.load().unwrap() else {
                panic!("expected a recovery");
            };
            assert_eq!(config, Config::default());
            assert_eq!(fs::read_to_string(&backup).unwrap(), content);
            backups.push(backup);
        }
        assert_ne!(backups[0], backups[1]);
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
