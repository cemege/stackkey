use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use serde::{Deserialize, Serialize};

use crate::{PadKey, Settings, SettingsChange, StoreError, store::write_atomically};

/// What another program can ask the app to do without an approval of the user. A change of
/// a task is not here: it needs an approval, thus it is a [`Proposal`](crate::Proposal).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Request {
    /// Changes the settings and returns them. An empty change only returns them.
    Settings {
        /// The settings to change.
        change: SettingsChange,
    },
    /// Runs the saved task of a key, the same as a key press.
    RunTask {
        /// The key that has the task.
        key: PadKey,
    },
    /// Stops the task that runs now, and removes the tasks that wait.
    StopTask,
    /// Opens the window with the keyboard setup.
    ShowSetup,
}

/// The answer of the app to a [`Request`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Answer {
    /// The app did it.
    Done,
    /// All settings, after the change.
    Settings {
        /// The settings.
        settings: Settings,
    },
    /// The app could not do it.
    Failed {
        /// The cause, in the language of the user.
        message: String,
    },
}

/// The app ignores a request that is older. For example, a task must not run a long time
/// after somebody asked for it.
const MAX_AGE: Duration = Duration::from_secs(60);

/// An answer that nobody reads stays for this time.
const MAX_ANSWER_AGE: Duration = Duration::from_secs(3600);

const REQUEST: &str = "request.json";
const ANSWER: &str = "answer.json";

/// The place where other programs put requests and the app puts answers.
///
/// Each request has its own file. The app removes the file before it starts the work. Thus
/// it does each request one time only, also after a crash.
#[derive(Debug, Clone)]
pub struct Mailbox {
    directory: PathBuf,
}

impl Mailbox {
    /// Uses the `requests` folder inside `directory`, the same directory that
    /// [`Store::new`](crate::Store::new) gets.
    #[must_use]
    pub fn new(directory: &Path) -> Self {
        Self {
            directory: directory.join("requests"),
        }
    }

    /// Writes a request and returns its identifier.
    ///
    /// # Errors
    ///
    /// Returns an error if it is not possible to write the file.
    pub fn send(&self, request: &Request) -> Result<String, StoreError> {
        let id = crate::proposal::new_id();
        write_atomically(&self.path(&id, REQUEST), request)?;
        Ok(id)
    }

    /// Tells if the app did not take the request until now.
    #[must_use]
    pub fn is_waiting(&self, id: &str) -> bool {
        self.path(id, REQUEST).exists()
    }

    /// Removes a request. Returns `false` if the app already took it.
    #[must_use]
    pub fn withdraw(&self, id: &str) -> bool {
        fs::remove_file(self.path(id, REQUEST)).is_ok()
    }

    /// Returns the answer to a request, if there is one, and removes it.
    #[must_use]
    pub fn take_answer(&self, id: &str) -> Option<Answer> {
        let path = self.path(id, ANSWER);
        let answer = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
        // The app removes the file later if this does not operate.
        let _ = fs::remove_file(path);
        Some(answer)
    }

    /// Returns the new requests with their identifiers, and removes them. Only the app
    /// calls this function.
    #[must_use]
    pub fn take_requests(&self) -> Vec<(String, Request)> {
        // Without a request, there is possibly no folder.
        let Ok(files) = fs::read_dir(&self.directory) else {
            return Vec::new();
        };
        files
            .filter_map(|file| take_request(&file.ok()?.path()))
            .collect()
    }

    /// Writes the answer to a request.
    ///
    /// # Errors
    ///
    /// Returns an error if it is not possible to write the file.
    pub fn answer(&self, id: &str, answer: &Answer) -> Result<(), StoreError> {
        write_atomically(&self.path(id, ANSWER), answer)
    }

    fn path(&self, id: &str, kind: &str) -> PathBuf {
        self.directory.join(format!("{id}.{kind}"))
    }
}

/// Reads and removes the file of a request. Also removes an old answer.
fn take_request(path: &Path) -> Option<(String, Request)> {
    let (id, kind) = path.file_name().and_then(OsStr::to_str)?.split_once('.')?;
    // A file with a time in the future is new.
    let age = path
        .metadata()
        .ok()?
        .modified()
        .ok()?
        .elapsed()
        .unwrap_or_default();
    if kind == ANSWER && age > MAX_ANSWER_AGE {
        let _ = fs::remove_file(path);
    }
    if kind != REQUEST {
        return None;
    }
    let bytes = fs::read(path);
    // Without this, the app would do the same request again and again.
    fs::remove_file(path).ok()?;
    if age > MAX_AGE {
        return None;
    }
    let request = serde_json::from_slice(&bytes.ok()?).ok()?;
    Some((id.to_owned(), request))
}

#[cfg(test)]
mod tests {
    use std::{fs::File, time::SystemTime};

    use super::*;

    fn mailbox() -> (tempfile::TempDir, Mailbox) {
        let directory = tempfile::tempdir().unwrap();
        let mailbox = Mailbox::new(directory.path());
        (directory, mailbox)
    }

    fn make_older(path: &Path, age: Duration) {
        let file = File::options().write(true).open(path).unwrap();
        file.set_modified(SystemTime::now() - age).unwrap();
    }

    #[test]
    fn the_app_gets_each_request_one_time_and_answers_it() {
        let (_directory, mailbox) = mailbox();
        assert_eq!(mailbox.take_requests(), []);
        let request = Request::RunTask { key: PadKey::C };
        let id = mailbox.send(&request).unwrap();
        assert!(mailbox.is_waiting(&id));
        assert_eq!(mailbox.take_requests(), [(id.clone(), request)]);
        assert!(!mailbox.is_waiting(&id));
        assert_eq!(mailbox.take_requests(), []);

        assert_eq!(mailbox.take_answer(&id), None);
        mailbox.answer(&id, &Answer::Done).unwrap();
        assert_eq!(mailbox.take_requests(), []);
        assert_eq!(mailbox.take_answer(&id), Some(Answer::Done));
        assert_eq!(mailbox.take_answer(&id), None);
    }

    #[test]
    fn a_withdrawn_or_old_request_does_nothing() {
        let (_directory, mailbox) = mailbox();
        let id = mailbox.send(&Request::StopTask).unwrap();
        assert!(mailbox.withdraw(&id));
        assert!(!mailbox.withdraw(&id));
        assert_eq!(mailbox.take_requests(), []);

        let id = mailbox.send(&Request::StopTask).unwrap();
        make_older(&mailbox.path(&id, REQUEST), MAX_AGE * 2);
        assert_eq!(mailbox.take_requests(), []);
        assert!(!mailbox.is_waiting(&id));
    }

    #[test]
    fn files_do_not_collect() {
        let (_directory, mailbox) = mailbox();
        mailbox.answer("old", &Answer::Done).unwrap();
        mailbox.answer("new", &Answer::Done).unwrap();
        make_older(&mailbox.path("old", ANSWER), MAX_ANSWER_AGE * 2);
        fs::write(mailbox.path("bad", REQUEST), r#"{"type":"saveTask"}"#).unwrap();
        assert_eq!(mailbox.take_requests(), []);
        let files = fs::read_dir(&mailbox.directory).unwrap().count();
        assert_eq!(files, 1);
        assert_eq!(mailbox.take_answer("new"), Some(Answer::Done));
    }
}
