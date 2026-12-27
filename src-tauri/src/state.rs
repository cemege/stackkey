use std::sync::{
    Mutex, MutexGuard, PoisonError,
    atomic::{AtomicBool, Ordering},
};

use stackkey_core::{
    Config, Decision, Inbox, LoadOutcome, PadKey, Proposal, SettingsChange, Store, StoreError, Task,
};
use tauri::{AppHandle, Manager as _};

use crate::language::Language;

/// Settings and start problems. The window and the worker use them together.
#[derive(Debug)]
pub struct AppState {
    store: Store,
    inbox: Inbox,
    config: Mutex<Config>,
    notices: Mutex<Vec<String>>,
    /// The proposals that the window shows. An approval applies to these and
    /// not to the files, because a file can change while the user reads.
    shown: Mutex<Vec<Proposal>>,
    /// The window must open the keyboard setup.
    setup: AtomicBool,
}

impl AppState {
    /// Reads the settings from the configuration directory of the user.
    pub fn load(app: &AppHandle) -> Result<Self, Box<dyn std::error::Error>> {
        let directory = app.path().app_config_dir()?;
        Ok(Self::open(Store::new(&directory), Inbox::new(&directory))?)
    }

    fn open(store: Store, inbox: Inbox) -> Result<Self, StoreError> {
        let mut notices = Vec::new();
        let config = match store.load()? {
            LoadOutcome::Loaded(config) => config,
            LoadOutcome::Fresh => Config::default(),
            LoadOutcome::Recovered { backup } => {
                let config = Config::default();
                notices.push(Language::find(config.language()).fill(
                    "notice.recovered",
                    &[("path", &backup.display().to_string())],
                ));
                config
            }
        };
        Ok(Self {
            store,
            inbox,
            config: Mutex::new(config),
            notices: Mutex::new(notices),
            shown: Mutex::default(),
            setup: AtomicBool::new(false),
        })
    }

    /// Returns a copy of all settings.
    pub fn config(&self) -> Config {
        lock(&self.config).clone()
    }

    /// Returns a copy of one task. Thus the settings are not locked while the
    /// task runs.
    pub fn task(&self, key: PadKey) -> Task {
        lock(&self.config).task(key).clone()
    }

    /// Validates and saves a task.
    pub fn save_task(&self, key: PadKey, task: Task) -> Result<(), String> {
        self.change(|config| {
            let language = Language::find(config.language());
            config
                .set_task(key, task)
                .map_err(|error| language.validation_error(error))
        })
    }

    /// Saves the settings that are in the settings file. The system has the autostart entry.
    pub fn save_settings(&self, change: SettingsChange) -> Result<(), String> {
        let SettingsChange {
            language,
            autostart: _,
            sound,
            model_light,
        } = change;
        if language.is_none() && sound.is_none() && model_light.is_none() {
            return Ok(());
        }
        self.change(|config| {
            if let Some(tag) = language {
                if !Language::exists(&tag) {
                    let language = Language::find(config.language());
                    return Err(language.fill(
                        "error.unknownLanguage",
                        &[("tag", &tag), ("tags", &Language::tags().join(", "))],
                    ));
                }
                config.set_language(&tag);
            }
            if let Some(sound) = sound {
                config.set_sound(sound);
            }
            if let Some(light) = model_light {
                config.set_model_light(light);
            }
            Ok(())
        })
    }

    /// Asks the window to open the keyboard setup. The window reads this when it opens,
    /// because it possibly does not exist now.
    pub fn request_setup(&self) {
        self.setup.store(true, Ordering::Release);
    }

    /// Tells one time if the window must open the keyboard setup.
    pub fn take_setup_request(&self) -> bool {
        self.setup.swap(false, Ordering::AcqRel)
    }

    /// Returns the language that the user selected.
    pub fn language(&self) -> Language {
        Language::find(lock(&self.config).language())
    }

    /// Reads the open proposals for the window.
    pub fn show_proposals(&self) -> Vec<Proposal> {
        let proposals = self.inbox.pending();
        lock(&self.shown).clone_from(&proposals);
        proposals
    }

    /// Does what the user decided about a proposal that the window shows.
    pub fn answer_proposal(&self, id: &str, decision: Decision) -> Result<(), String> {
        let mut shown = lock(&self.shown);
        let Some(index) = shown.iter().position(|proposal| proposal.id() == id) else {
            return Err(self.language().text("error.oldProposal").to_owned());
        };
        let proposal = &shown[index];
        if decision == Decision::Approved {
            self.save_task(proposal.key(), proposal.task().clone())?;
        }
        self.inbox
            .decide(proposal, decision)
            .map_err(|error| error.to_string())?;
        shown.remove(index);
        Ok(())
    }

    /// Changes the settings on the disk first and then in the memory.
    fn change(&self, edit: impl FnOnce(&mut Config) -> Result<(), String>) -> Result<(), String> {
        let mut config = lock(&self.config);
        let mut updated = config.clone();
        edit(&mut updated)?;
        self.store
            .save(&updated)
            .map_err(|error| error.to_string())?;
        *config = updated;
        Ok(())
    }

    /// Adds a message that the window shows when it opens.
    pub fn add_notice(&self, notice: String) {
        lock(&self.notices).push(notice);
    }

    /// Returns the messages for the window.
    pub fn notices(&self) -> Vec<String> {
        lock(&self.notices).clone()
    }
}

/// Ignores a poisoned lock. Each change above replaces a full value, thus the
/// data is correct also after a panic in a different thread.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use stackkey_core::{LightMode, ModelLight, ProposalStatus, Step};

    use super::*;

    fn language(tag: &str) -> SettingsChange {
        SettingsChange {
            language: Some(tag.into()),
            ..SettingsChange::default()
        }
    }

    fn task(name: &str) -> Task {
        Task {
            name: name.into(),
            steps: vec![Step::Wait { ms: 1 }],
        }
    }

    fn open(directory: &Path) -> AppState {
        AppState::open(Store::new(directory), Inbox::new(directory)).unwrap()
    }

    #[test]
    fn saved_changes_are_there_after_a_restart() {
        let directory = tempfile::tempdir().unwrap();
        let state = open(directory.path());
        assert_eq!(state.config(), Config::default());
        state.save_task(PadKey::C, task("New")).unwrap();
        state.save_settings(language("tr")).unwrap();
        assert_eq!(state.task(PadKey::C), task("New"));

        let restarted = open(directory.path());
        assert_eq!(restarted.config(), state.config());
        assert_eq!(restarted.config().language(), "tr");
        assert_eq!(restarted.notices(), Vec::<String>::new());
    }

    #[test]
    fn a_refused_task_changes_nothing() {
        let directory = tempfile::tempdir().unwrap();
        let state = open(directory.path());
        state.save_task(PadKey::C, task("Old")).unwrap();
        assert!(state.save_task(PadKey::C, task("")).is_err());
        assert_eq!(state.task(PadKey::C), task("Old"));
        assert_eq!(open(directory.path()).task(PadKey::C), task("Old"));
    }

    #[test]
    fn only_the_settings_in_the_change_change() {
        let directory = tempfile::tempdir().unwrap();
        let state = open(directory.path());
        state.save_settings(SettingsChange::default()).unwrap();
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 0);

        let light = ModelLight {
            mode: LightMode::Single,
            hue: None,
        };
        let change = SettingsChange {
            sound: Some(false),
            model_light: Some(light),
            ..SettingsChange::default()
        };
        state.save_settings(change).unwrap();
        state.save_settings(language("tr")).unwrap();
        let config = open(directory.path()).config();
        assert_eq!(config.language(), "tr");
        assert!(!config.sound());
        assert_eq!(config.model_light(), light);
    }

    #[test]
    fn an_unknown_language_changes_nothing() {
        let directory = tempfile::tempdir().unwrap();
        let state = open(directory.path());
        let change = SettingsChange {
            sound: Some(false),
            ..language("xx")
        };
        let error = state.save_settings(change).unwrap_err();
        assert!(error.contains("xx") && error.contains("en, tr"), "{error}");
        assert_eq!(state.config(), Config::default());
    }

    #[test]
    fn the_window_opens_the_setup_one_time() {
        let directory = tempfile::tempdir().unwrap();
        let state = open(directory.path());
        assert!(!state.take_setup_request());
        state.request_setup();
        assert!(state.take_setup_request());
        assert!(!state.take_setup_request());
    }

    #[test]
    fn the_memory_does_not_change_when_the_disk_refuses() {
        let directory = tempfile::tempdir().unwrap();
        let folder = directory.path().join("settings");
        let state = open(&folder);
        // A file with the name of the folder makes each save fail.
        fs::write(&folder, "").unwrap();
        assert!(state.save_task(PadKey::C, task("New")).is_err());
        assert!(state.save_settings(language("tr")).is_err());
        assert_eq!(state.config(), Config::default());
    }

    #[test]
    fn a_damaged_file_gives_the_defaults_and_a_notice() {
        let directory = tempfile::tempdir().unwrap();
        let state = open(directory.path());
        state.save_task(PadKey::C, task("New")).unwrap();
        let file = fs::read_dir(directory.path())
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        fs::write(&file, "{").unwrap();

        let state = open(directory.path());
        assert_eq!(state.config(), Config::default());
        let backup = fs::read_dir(directory.path())
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let notices = state.notices();
        assert_eq!(notices.len(), 1);
        assert!(notices[0].contains(&backup.display().to_string()));
        assert_eq!(fs::read_to_string(backup).unwrap(), "{");
    }

    #[test]
    fn only_an_approval_changes_the_task() {
        for decision in [Decision::Approved, Decision::Rejected] {
            let directory = tempfile::tempdir().unwrap();
            let state = open(directory.path());
            let old = state.task(PadKey::C);
            let inbox = Inbox::new(directory.path());
            let proposal = inbox.submit(PadKey::C, task("New")).unwrap();
            assert_eq!(state.show_proposals(), std::slice::from_ref(&proposal));
            assert_eq!(state.task(PadKey::C), old);

            state.answer_proposal(proposal.id(), decision).unwrap();
            let expected = match decision {
                Decision::Approved => task("New"),
                Decision::Rejected => old,
            };
            assert_eq!(state.task(PadKey::C), expected);
            let saved = Store::new(directory.path()).read().unwrap();
            assert_eq!(*saved.task(PadKey::C), expected);
            assert_eq!(
                inbox.status(proposal.id()),
                ProposalStatus::Decided(decision)
            );
            assert_eq!(state.show_proposals(), []);
        }
    }

    #[test]
    fn an_approval_applies_to_the_task_that_the_user_read() {
        let directory = tempfile::tempdir().unwrap();
        let state = open(directory.path());
        let inbox = Inbox::new(directory.path());
        let read = inbox.submit(PadKey::V, task("Read")).unwrap();
        state.show_proposals();
        let later = inbox.submit(PadKey::V, task("Later")).unwrap();

        let error = state.answer_proposal(later.id(), Decision::Approved);
        assert!(error.is_err());
        assert_eq!(state.task(PadKey::V), *Config::default().task(PadKey::V));

        state
            .answer_proposal(read.id(), Decision::Approved)
            .unwrap();
        assert_eq!(state.task(PadKey::V), task("Read"));
        assert_eq!(state.show_proposals(), [later]);
    }
}
