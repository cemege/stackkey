use std::sync::{Mutex, MutexGuard, PoisonError};

use stackkey_core::{Config, LoadOutcome, PadKey, Store, Task};
use tauri::{AppHandle, Manager as _};

/// Settings and start-up problems, shared by the window and the worker.
#[derive(Debug)]
pub struct AppState {
    store: Store,
    config: Mutex<Config>,
    notices: Mutex<Vec<String>>,
}

impl AppState {
    /// Reads the settings from the user's configuration directory.
    pub fn load(app: &AppHandle) -> Result<Self, Box<dyn std::error::Error>> {
        let store = Store::new(&app.path().app_config_dir()?);
        let mut notices = Vec::new();
        let config = match store.load()? {
            LoadOutcome::Loaded(config) | LoadOutcome::Fresh(config) => config,
            LoadOutcome::Recovered { config, backup } => {
                notices.push(format!(
                    "Ayar dosyası okunamadı, varsayılan görevler yüklendi. Eski dosya burada duruyor: {}",
                    backup.display()
                ));
                config
            }
        };
        Ok(Self {
            store,
            config: Mutex::new(config),
            notices: Mutex::new(notices),
        })
    }

    /// Returns a copy of all settings.
    pub fn config(&self) -> Config {
        lock(&self.config).clone()
    }

    /// Returns a copy of one task, so no lock is held while it runs.
    pub fn task(&self, key: PadKey) -> Task {
        lock(&self.config).task(key).clone()
    }

    /// Validates and stores a task. Memory changes only once the disk has.
    pub fn save_task(&self, key: PadKey, task: Task) -> Result<(), String> {
        let mut config = lock(&self.config);
        let mut updated = config.clone();
        updated
            .set_task(key, task)
            .map_err(|error| error.to_string())?;
        self.store
            .save(&updated)
            .map_err(|error| error.to_string())?;
        *config = updated;
        Ok(())
    }

    /// Records something the user should read when the window opens.
    pub fn add_notice(&self, notice: String) {
        lock(&self.notices).push(notice);
    }

    /// Returns the recorded notices.
    pub fn notices(&self) -> Vec<String> {
        lock(&self.notices).clone()
    }
}

/// Every write above replaces a whole value, so the data stays sound even if a
/// thread panicked while holding the lock.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
