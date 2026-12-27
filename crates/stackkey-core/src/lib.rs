//! Core of stackkey: what a key can do, which tasks are acceptable, how they are
//! stored and in which order they run.
//!
//! Nothing here touches the keyboard, the screen or a window. The desktop app
//! supplies those through the [`Executor`] trait, so the rules can be tested on
//! any machine.

mod chord;
mod config;
mod runner;
mod store;
mod task;

pub use chord::{Chord, KeyName, Modifier};
pub use config::{Config, PadKey};
pub use runner::{Executor, StepError, run_task};
pub use store::{LoadOutcome, Store, StoreError};
pub use task::{Limits, MediaKey, Step, Task, ValidationError};
