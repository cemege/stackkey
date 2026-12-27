//! Runs the script of a step and collects its output.
//!
//! The rules that keep this safe:
//!
//! - StackKey finds the interpreter itself and starts it with an absolute path.
//! - The source goes into a private temporary file. It is never a part of a
//!   command line, thus there is nothing to escape.
//! - A script has a time limit, and the user can stop it. Then all processes
//!   that the script started also end.
//! - The output stays in the memory. This crate does not write it to a log or a
//!   file, because it can contain private data.

mod interpreter;
mod output;
mod run;
mod stop;

pub use output::Output;
pub use run::{End, RunError, ScriptRun, run};
pub use stop::StopSignal;
