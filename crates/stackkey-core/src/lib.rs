//! Core of StackKey. It defines the tasks, their rules, their storage and the
//! sequence of their steps.
//!
//! This crate does not use the keyboard, the screen or a window. The desktop
//! app supplies them through the [`Executor`] trait. Thus you can test the
//! rules on all computers.

mod chord;
mod config;
mod mailbox;
mod proposal;
mod runner;
mod script;
mod settings;
mod store;
mod task;

pub use chord::{Chord, KeyName, Modifier};
pub use config::{Config, PadKey};
pub use mailbox::{Answer, Mailbox, Request};
pub use proposal::{Decision, Inbox, Proposal, ProposalError, ProposalStatus};
pub use runner::{ActionError, Executor, StepError, run_task};
pub use script::{Script, ScriptLanguage};
pub use settings::{Hue, HueError, LightMode, ModelLight, Settings, SettingsChange};
pub use store::{LoadOutcome, Store, StoreError};
pub use task::{Limits, MediaKey, Step, StepProblem, Task, ValidationError};
