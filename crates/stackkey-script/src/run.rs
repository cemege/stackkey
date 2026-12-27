use std::{
    env, fs, io,
    path::Path,
    process::{ExitStatus, Stdio},
    time::{Duration, Instant},
};

use process_wrap::std::{ChildWrapper, CommandWrap};
use stackkey_core::{Script, ScriptLanguage};
use thiserror::Error;

use crate::{Output, StopSignal, interpreter, output::Collector};

/// Time between two checks of a script that runs.
const POLL: Duration = Duration::from_millis(20);
/// Maximum time to wait for the last output after the end of a script.
const LAST_OUTPUT: Duration = Duration::from_millis(500);

/// How a script ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The script ended with this exit code. Zero means success.
    Exited(i32),
    /// A signal from the system ended the script.
    Killed,
    /// The script used all its time. StackKey ended it.
    TimedOut,
    /// The user stopped the script.
    Stopped,
}

/// The result of a script that started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptRun {
    /// How the script ended.
    pub end: End,
    /// The text that it wrote.
    pub output: Output,
}

/// Why a script did not start.
#[derive(Debug, Error)]
pub enum RunError {
    /// This computer does not have the interpreter.
    #[error("there is no interpreter for {0:?}")]
    NoInterpreter(ScriptLanguage),
    /// The operating system did not permit an operation.
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Runs `script` and waits for its end.
///
/// A program that the script starts in the background continues to run after the
/// script ends. But if the script uses all its time or `stop` is set, these
/// programs also end.
///
/// # Errors
///
/// Returns an error if the script cannot start. A script that fails is not an
/// error here: see [`ScriptRun::end`].
pub fn run(script: &Script, stop: &StopSignal) -> Result<ScriptRun, RunError> {
    // Only the user can read this directory. It goes away at the end.
    let directory = tempfile::Builder::new().prefix("stackkey-").tempdir()?;
    let (name, start) = interpreter::file_format(script.language);
    let file = directory.path().join(name);
    // Bash does not accept Windows line ends.
    fs::write(
        &file,
        start.to_owned() + &script.source.replace("\r\n", "\n"),
    )?;

    let mut child = spawn(script.language, &file)?;
    let stdout = child.stdout().take().map(Collector::start);
    let stderr = child.stderr().take().map(Collector::start);

    let end = wait(&mut *child, script.timeout(), stop).inspect_err(|_| {
        // Without this, the script continues and has no time limit.
        let _ = child.start_kill();
    })?;
    let finish = |collector: Option<Collector>| {
        collector.map_or_else(Default::default, |stream| stream.finish(LAST_OUTPUT))
    };
    let (stdout, stdout_cut) = finish(stdout);
    let (stderr, stderr_cut) = finish(stderr);
    Ok(ScriptRun {
        end,
        output: Output {
            stdout,
            stderr,
            cut: stdout_cut || stderr_cut,
        },
    })
}

/// Starts the interpreter in its own group. Thus StackKey can end the script and
/// all processes that it started.
fn spawn(language: ScriptLanguage, file: &Path) -> Result<Box<dyn ChildWrapper>, RunError> {
    let mut command =
        interpreter::command(language, file).ok_or(RunError::NoInterpreter(language))?;
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(home) = env::home_dir().filter(|home| home.is_dir()) {
        command.current_dir(home);
    }
    let mut command = CommandWrap::from(command);
    #[cfg(windows)]
    {
        use process_wrap::std::{CreationFlags, JobObject};
        /// Prevents a console window. The value is from the Windows headers.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command
            .wrap(CreationFlags(CREATE_NO_WINDOW))
            .wrap(JobObject);
    }
    #[cfg(unix)]
    command.wrap(process_wrap::std::ProcessGroup::leader());
    Ok(command.spawn()?)
}

/// Waits until the script ends, uses all its time or gets the stop signal.
fn wait(child: &mut dyn ChildWrapper, limit: Duration, stop: &StopSignal) -> io::Result<End> {
    let start = Instant::now();
    loop {
        // The outer child waits for the full group. The inner child is only the
        // interpreter.
        if let Some(status) = child.inner_mut().try_wait()? {
            return Ok(exit(status));
        }
        let end = if stop.wait(POLL) {
            End::Stopped
        } else if start.elapsed() >= limit {
            End::TimedOut
        } else {
            continue;
        };
        return kill(child, end);
    }
}

/// Ends the interpreter and all processes in its group. Returns `end`.
fn kill(child: &mut dyn ChildWrapper, end: End) -> io::Result<End> {
    if let Err(error) = child.start_kill() {
        // The script can end immediately before this call. Then there is no
        // process to kill, and that is not an error.
        return match child.inner_mut().try_wait()? {
            Some(status) => Ok(exit(status)),
            None => Err(error),
        };
    }
    child.wait()?;
    Ok(end)
}

fn exit(status: ExitStatus) -> End {
    status.code().map_or(End::Killed, End::Exited)
}
