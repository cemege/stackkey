use std::{
    fs,
    path::{Path, PathBuf},
    process,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use thiserror::Error;

use crate::{PadKey, StoreError, Task, ValidationError, store::write_atomically};

/// A change that another program wants to make. It has no effect until the user
/// approves it in the app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    id: String,
    key: PadKey,
    task: Task,
}

impl Proposal {
    /// Identifies this proposal in [`Inbox::status`].
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The key that gets the task.
    #[must_use]
    pub fn key(&self) -> PadKey {
        self.key
    }

    /// The proposed task.
    #[must_use]
    pub fn task(&self) -> &Task {
        &self.task
    }
}

/// What the user decided about a [`Proposal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Decision {
    /// The task is now on the key.
    Approved,
    /// The key keeps its task.
    Rejected,
}

/// The status of a [`Proposal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposalStatus {
    /// The user has not answered yet.
    Pending,
    /// The user has answered.
    Decided(Decision),
    /// There is no such identifier, or a newer proposal for the same key
    /// replaced this one.
    Unknown,
}

/// Why the [`Inbox`] did not accept a proposal.
#[derive(Debug, Error)]
pub enum ProposalError {
    /// The task breaks a rule.
    #[error(transparent)]
    Invalid(#[from] ValidationError),
    /// It was not possible to write the proposal.
    #[error(transparent)]
    Store(#[from] StoreError),
}

#[derive(Debug, Serialize, Deserialize)]
struct Answer {
    id: String,
    decision: Decision,
}

/// The place where other programs put proposals and the app puts answers.
///
/// Each key has one proposal file and one answer file. Thus the number of
/// proposals has a limit. Only the other program writes the proposal file and
/// only the app writes the answer file. A proposal is open until the answer
/// file contains its identifier.
#[derive(Debug, Clone)]
pub struct Inbox {
    directory: PathBuf,
}

impl Inbox {
    /// Uses the `proposals` folder inside `directory`, the same directory that
    /// [`Store::new`](crate::Store::new) gets.
    #[must_use]
    pub fn new(directory: &Path) -> Self {
        Self {
            directory: directory.join("proposals"),
        }
    }

    /// Validates a task and keeps it for the user. It replaces an open proposal
    /// for the same key.
    ///
    /// # Errors
    ///
    /// Returns an error if the task breaks a rule or it is not possible to write the file.
    pub fn submit(&self, key: PadKey, task: Task) -> Result<Proposal, ProposalError> {
        task.validate()?;
        let proposal = Proposal {
            id: new_id(),
            key,
            task,
        };
        write_atomically(&self.proposal_path(key), &proposal)?;
        Ok(proposal)
    }

    /// Returns the proposals that wait for an answer, from the left key to the
    /// right key. Ignores a file that is damaged or breaks a rule.
    #[must_use]
    pub fn pending(&self) -> Vec<Proposal> {
        PadKey::ALL
            .into_iter()
            .filter_map(|key| {
                let proposal = self.proposal(key)?;
                let answered = self.answer(key).is_some_and(|a| a.id == proposal.id);
                (!answered && proposal.task.validate().is_ok()).then_some(proposal)
            })
            .collect()
    }

    /// Writes the answer of the user. If the user approves, the app must save
    /// the task before it calls this function.
    ///
    /// # Errors
    ///
    /// Returns an error if it is not possible to write the file.
    pub fn decide(&self, proposal: &Proposal, decision: Decision) -> Result<(), StoreError> {
        let answer = Answer {
            id: proposal.id.clone(),
            decision,
        };
        write_atomically(&self.answer_path(proposal.key), &answer)
    }

    /// Returns the status of the proposal with this identifier.
    #[must_use]
    pub fn status(&self, id: &str) -> ProposalStatus {
        // Read the answers first. The file of a proposal stays after the answer.
        if let Some(answer) = PadKey::ALL
            .into_iter()
            .filter_map(|key| self.answer(key))
            .find(|answer| answer.id == id)
        {
            return ProposalStatus::Decided(answer.decision);
        }
        let is_open = PadKey::ALL
            .into_iter()
            .filter_map(|key| self.proposal(key))
            .any(|proposal| proposal.id == id);
        if is_open {
            ProposalStatus::Pending
        } else {
            ProposalStatus::Unknown
        }
    }

    fn proposal(&self, key: PadKey) -> Option<Proposal> {
        read(&self.proposal_path(key)).filter(|proposal: &Proposal| proposal.key == key)
    }

    fn answer(&self, key: PadKey) -> Option<Answer> {
        read(&self.answer_path(key))
    }

    fn proposal_path(&self, key: PadKey) -> PathBuf {
        self.directory.join(format!("{key}.json"))
    }

    fn answer_path(&self, key: PadKey) -> PathBuf {
        self.directory.join(format!("{key}.answer.json"))
    }
}

fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// The identifier is different for each proposal on this computer. It is not a
/// secret.
pub(crate) fn new_id() -> String {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("{:x}-{:x}", since_epoch.as_nanos(), process::id())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Step;

    fn task(name: &str) -> Task {
        Task {
            name: name.into(),
            steps: vec![Step::Wait { ms: 1 }],
        }
    }

    fn inbox() -> (tempfile::TempDir, Inbox) {
        let directory = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(directory.path());
        (directory, inbox)
    }

    #[test]
    fn a_proposal_waits_until_the_user_decides() {
        for decision in [Decision::Approved, Decision::Rejected] {
            let (_directory, inbox) = inbox();
            assert_eq!(inbox.pending(), []);

            let proposal = inbox.submit(PadKey::C, task("New")).unwrap();
            assert_eq!(inbox.pending(), std::slice::from_ref(&proposal));
            assert_eq!(inbox.status(proposal.id()), ProposalStatus::Pending);

            inbox.decide(&proposal, decision).unwrap();
            assert_eq!(inbox.pending(), []);
            assert_eq!(
                inbox.status(proposal.id()),
                ProposalStatus::Decided(decision)
            );
        }
    }

    #[test]
    fn a_newer_proposal_replaces_only_the_one_for_the_same_key() {
        let (_directory, inbox) = inbox();
        let other = inbox.submit(PadKey::Logo, task("Other")).unwrap();
        let old = inbox.submit(PadKey::V, task("Old")).unwrap();
        let new = inbox.submit(PadKey::V, task("New")).unwrap();
        assert_eq!(inbox.pending(), [other, new.clone()]);
        assert_eq!(inbox.status(old.id()), ProposalStatus::Unknown);

        // The user reads the old proposal while the new proposal arrives.
        inbox.decide(&old, Decision::Approved).unwrap();
        assert_eq!(
            inbox.status(old.id()),
            ProposalStatus::Decided(Decision::Approved)
        );
        assert_eq!(inbox.status(new.id()), ProposalStatus::Pending);
    }

    #[test]
    fn unacceptable_tasks_never_reach_the_user() {
        let (_directory, inbox) = inbox();
        let bad = Task {
            name: "Bad".into(),
            steps: vec![Step::OpenUrl {
                url: "file:///x".into(),
            }],
        };
        assert!(matches!(
            inbox.submit(PadKey::C, bad.clone()),
            Err(ProposalError::Invalid(_))
        ));

        // A different program can write the file without a check.
        let forged = Proposal {
            id: "1".into(),
            key: PadKey::C,
            task: bad,
        };
        write_atomically(&inbox.proposal_path(PadKey::C), &forged).unwrap();
        fs::write(inbox.proposal_path(PadKey::V), "{ half").unwrap();
        assert_eq!(inbox.pending(), []);
    }

    #[test]
    fn a_file_is_only_for_its_own_key() {
        let (_directory, inbox) = inbox();
        inbox.submit(PadKey::C, task("New")).unwrap();
        fs::rename(
            inbox.proposal_path(PadKey::C),
            inbox.proposal_path(PadKey::V),
        )
        .unwrap();
        assert_eq!(inbox.pending(), []);
    }
}
