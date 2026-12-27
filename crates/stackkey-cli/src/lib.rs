//! Command line of `StackKey` for AI agents and scripts.
//!
//! It shows the tasks and proposes changes. It does not change the settings and
//! it does not run a task. The user approves or rejects each change in the app.
//!
//! It also sets the lights of the keyboard. This needs no approval, because the user sees
//! the result immediately and can change it with the keys. It also does not need the app.
//!
//! The program itself is in `src-tauri/src/bin`, because Tauri puts only the
//! programs of that package in the installer.

mod app;
mod input;

use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    thread,
    time::{Duration, Instant},
};

use clap::{Parser, Subcommand, ValueEnum};
use serde::Serialize;
use stackkey_core::{Decision, Inbox, PadKey, ProposalError, ProposalStatus, Store, StoreError};
use stackkey_device::{Brightness, Color, Effect, LightChange, LightRequest, Lights, LightsError};
use thiserror::Error;

/// The instructions for the agent. `stackkey-cli guide` prints them.
const GUIDE: &str = include_str!("../guide.md");

/// Time between two checks for the answer of the user.
const POLL: Duration = Duration::from_millis(250);

#[derive(Debug, Parser)]
#[command(
    name = "stackkey-cli",
    version,
    about = "Shows the tasks of the StackKey keys and proposes changes. The user approves each change in the app. Also sets the lights of the keyboard.",
    after_help = "AI agents: run `stackkey-cli guide` first."
)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print the instructions for AI agents, with the format of a task
    Guide,
    /// Print the current tasks as JSON
    Show {
        /// Print only the task of this key
        key: Option<Key>,
    },
    /// Propose a new task for a key and wait for the answer of the user
    Propose {
        /// The key that gets the task
        key: Key,
        /// A JSON file with the task, or - to read the task from the standard input
        #[arg(long, value_name = "PATH")]
        file: PathBuf,
        /// Maximum time to wait for the answer
        #[arg(long, value_name = "SECONDS", default_value_t = 60)]
        wait: u32,
    },
    /// Print the answer of the user to an earlier proposal
    Status {
        /// The id that `propose` printed
        id: String,
    },
    /// Read or set the lights of the keyboard, without a question to the user
    #[command(subcommand)]
    Lights(LightsCommand),
}

#[derive(Debug, Subcommand)]
enum LightsCommand {
    /// Print the lights as JSON
    Show,
    /// Set the lights to off
    Off,
    /// Set the lights to on, and change the effect, the color or the brightness
    On {
        /// The effect. The default is the current one, or `solid` if you give a color
        #[arg(long)]
        effect: Option<Effect>,
        /// The color, such as ff8800. The brightness is a separate option
        #[arg(long, value_name = "RRGGBB")]
        color: Option<Color>,
        /// The brightness from 1 to 100
        #[arg(long, value_name = "PERCENT")]
        brightness: Option<Brightness>,
    },
}

impl From<LightsCommand> for LightRequest {
    fn from(command: LightsCommand) -> Self {
        match command {
            LightsCommand::Show => Self::Read,
            LightsCommand::Off => Self::Off,
            LightsCommand::On {
                effect,
                color,
                brightness,
            } => Self::On(LightChange {
                // Many effects do not show the color. A color without an effect must be visible.
                effect: effect.or(color.map(|_| Effect::Solid)),
                color,
                brightness,
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Key {
    /// The left key, with the Stack Overflow logo
    Logo,
    /// The key in the middle
    C,
    /// The right key
    V,
}

impl From<Key> for PadKey {
    fn from(key: Key) -> Self {
        match key {
            Key::Logo => Self::Logo,
            Key::C => Self::C,
            Key::V => Self::V,
        }
    }
}

/// How a proposal ended. The exit code tells the same as the JSON output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Outcome {
    Approved,
    Rejected,
    Pending,
    Unknown,
}

impl Outcome {
    /// The guide contains these numbers. Code 1 is an error and code 2 is an
    /// incorrect command line.
    const fn exit_code(self) -> u8 {
        match self {
            Self::Approved => 0,
            Self::Rejected => 3,
            Self::Pending => 4,
            Self::Unknown => 5,
        }
    }
}

impl From<ProposalStatus> for Outcome {
    fn from(status: ProposalStatus) -> Self {
        match status {
            ProposalStatus::Decided(Decision::Approved) => Self::Approved,
            ProposalStatus::Decided(Decision::Rejected) => Self::Rejected,
            ProposalStatus::Pending => Self::Pending,
            ProposalStatus::Unknown => Self::Unknown,
        }
    }
}

#[derive(Debug, Serialize)]
struct Report<'a> {
    id: &'a str,
    status: Outcome,
}

#[derive(Debug, Error)]
enum CliError {
    #[error("cannot find the configuration directory of the user")]
    NoDirectory,
    #[error(transparent)]
    Input(#[from] input::InputError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("cannot propose the task: {0}")]
    Proposal(#[from] ProposalError),
    #[error(transparent)]
    Lights(#[from] LightsError),
    #[error("cannot write the output: {0}")]
    Output(#[from] std::io::Error),
    #[error("cannot write the output: {0}")]
    Json(#[from] serde_json::Error),
}

/// Runs the program with the arguments of this process.
pub fn main() -> ExitCode {
    let arguments = Arguments::parse();
    let result = app::config_directory()
        .ok_or(CliError::NoDirectory)
        .and_then(|directory| {
            execute(
                arguments.command,
                &directory,
                &mut std::io::stdin().lock(),
                &mut std::io::stdout().lock(),
                app::show,
                stackkey_device::request_lights,
            )
        });
    match result {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Runs one command. `show_app` brings the app to the front, or starts it. `lights` sends a
/// request to the keyboard.
fn execute(
    command: Command,
    directory: &Path,
    stdin: &mut impl Read,
    out: &mut impl Write,
    show_app: impl FnOnce() -> std::io::Result<()>,
    lights: impl FnOnce(LightRequest) -> Result<Lights, LightsError>,
) -> Result<u8, CliError> {
    match command {
        Command::Guide => {
            out.write_all(GUIDE.as_bytes())?;
            Ok(0)
        }
        Command::Show { key } => {
            let config = Store::new(directory).read()?;
            match key {
                Some(key) => print(out, config.task(key.into()))?,
                None => print(out, &config)?,
            }
            Ok(0)
        }
        Command::Propose { key, file, wait } => {
            let task = input::read_task(&file, stdin)?;
            let inbox = Inbox::new(directory);
            let proposal = inbox.submit(key.into(), task)?;
            if let Err(error) = show_app() {
                eprintln!("warning: cannot open StackKey ({error}). Ask the user to open it.");
            }
            let limit = Duration::from_secs(u64::from(wait));
            let status = wait_for_answer(&inbox, proposal.id(), limit);
            report(out, proposal.id(), status)
        }
        Command::Status { id } => report(out, &id, Inbox::new(directory).status(&id)),
        Command::Lights(command) => {
            print(out, &lights(command.into())?)?;
            Ok(0)
        }
    }
}

fn wait_for_answer(inbox: &Inbox, id: &str, limit: Duration) -> ProposalStatus {
    let start = Instant::now();
    loop {
        let status = inbox.status(id);
        let rest = limit.saturating_sub(start.elapsed());
        if status != ProposalStatus::Pending || rest.is_zero() {
            return status;
        }
        thread::sleep(POLL.min(rest));
    }
}

fn report(out: &mut impl Write, id: &str, status: ProposalStatus) -> Result<u8, CliError> {
    let status = Outcome::from(status);
    print(out, &Report { id, status })?;
    Ok(status.exit_code())
}

fn print(out: &mut impl Write, value: &impl Serialize) -> Result<(), CliError> {
    serde_json::to_writer_pretty(&mut *out, value)?;
    writeln!(out)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use clap::CommandFactory as _;
    use stackkey_core::{Config, Task};

    use super::*;

    const TASK: &str = r#"{"name":"New","steps":[{"type":"wait","ms":1}]}"#;

    /// Runs a command line. Returns the exit code and the output.
    fn run(
        directory: &Path,
        line: &[&str],
        stdin: &str,
        show_app: impl FnOnce() -> std::io::Result<()>,
    ) -> Result<(u8, String), CliError> {
        let line = [&["stackkey-cli"], line].concat();
        let command = Arguments::try_parse_from(line).unwrap().command;
        let mut out = Vec::new();
        let code = execute(
            command,
            directory,
            &mut stdin.as_bytes(),
            &mut out,
            show_app,
            |_| panic!("this command does not use the lights"),
        )?;
        Ok((code, String::from_utf8(out).unwrap()))
    }

    #[expect(clippy::unnecessary_wraps, reason = "the type of show_app")]
    fn no_answer() -> std::io::Result<()> {
        Ok(())
    }

    fn field(json: &str, name: &str) -> String {
        let value: serde_json::Value = serde_json::from_str(json).unwrap();
        value[name].as_str().unwrap().to_owned()
    }

    #[test]
    fn the_command_line_is_consistent() {
        Arguments::command().debug_assert();
    }

    #[test]
    fn show_prints_tasks_that_propose_accepts() {
        let directory = tempfile::tempdir().unwrap();
        let (_, all) = run(directory.path(), &["show"], "", no_answer).unwrap();
        assert_eq!(
            serde_json::from_str::<Config>(&all).unwrap(),
            Config::default()
        );

        let (_, one) = run(directory.path(), &["show", "v"], "", no_answer).unwrap();
        let line = ["propose", "c", "--file", "-", "--wait", "0"];
        run(directory.path(), &line, &one, no_answer).unwrap();
        let pending = Inbox::new(directory.path()).pending();
        assert_eq!(pending[0].key(), PadKey::C);
        assert_eq!(pending[0].task(), Config::default().task(PadKey::V));
    }

    #[test]
    fn a_proposal_returns_the_answer_of_the_user() {
        for (decision, code, text) in [
            (Decision::Approved, 0, "approved"),
            (Decision::Rejected, 3, "rejected"),
        ] {
            let directory = tempfile::tempdir().unwrap();
            let inbox = Inbox::new(directory.path());
            let user = || {
                inbox.decide(&inbox.pending()[0], decision).unwrap();
                Ok(())
            };
            let line = ["propose", "v", "--file", "-"];
            let (exit, out) = run(directory.path(), &line, TASK, user).unwrap();
            assert_eq!((exit, field(&out, "status").as_str()), (code, text));
        }
    }

    #[test]
    fn a_proposal_without_an_answer_changes_nothing() {
        let directory = tempfile::tempdir().unwrap();
        let line = ["propose", "v", "--file", "-", "--wait", "0"];
        let (exit, out) = run(directory.path(), &line, TASK, no_answer).unwrap();
        assert_eq!((exit, field(&out, "status").as_str()), (4, "pending"));
        assert_eq!(
            Store::new(directory.path()).read().unwrap(),
            Config::default()
        );

        let id = field(&out, "id");
        for (id, code) in [(id.as_str(), 4), ("x", 5)] {
            let result = run(directory.path(), &["status", id], "", no_answer);
            assert_eq!(result.unwrap().0, code);
        }
    }

    #[test]
    fn the_app_opens_only_for_an_acceptable_task() {
        let directory = tempfile::tempdir().unwrap();
        let opened = Cell::new(false);
        let open = || {
            opened.set(true);
            Ok(())
        };
        let bad = r#"{"name":"","steps":[]}"#;
        let line = ["propose", "v", "--file", "-", "--wait", "0"];
        let error = run(directory.path(), &line, bad, open).unwrap_err();
        assert!(matches!(error, CliError::Proposal(_)));
        assert!(!opened.get());

        // The proposal stays available if the app does not start.
        let broken = || Err(std::io::Error::other("no app"));
        let (exit, _) = run(directory.path(), &line, TASK, broken).unwrap();
        assert_eq!(exit, 4);
    }

    /// Runs a `lights` command. Returns the request to the keyboard and the output.
    fn run_lights(line: &[&str], answer: Lights) -> (LightRequest, String) {
        let line = [&["stackkey-cli", "lights"], line].concat();
        let command = Arguments::try_parse_from(line).unwrap().command;
        let mut out = Vec::new();
        let mut sent = None;
        let code = execute(
            command,
            Path::new("unused"),
            &mut std::io::empty(),
            &mut out,
            || panic!("the lights do not need the app"),
            |request| {
                sent = Some(request);
                Ok(answer)
            },
        );
        assert_eq!(code.unwrap(), 0);
        (sent.unwrap(), String::from_utf8(out).unwrap())
    }

    #[test]
    fn an_agent_reads_and_sets_the_lights() {
        for (line, request) in [
            (&["show"][..], LightRequest::Read),
            (&["off"], LightRequest::Off),
            (&["on"], LightRequest::On(LightChange::default())),
            (
                &["on", "--effect", "rainbow-mood", "--brightness", "40"],
                LightRequest::On(LightChange {
                    effect: Some(Effect::RainbowMood),
                    color: None,
                    brightness: Some("40".parse().unwrap()),
                }),
            ),
            // A color without an effect must be visible.
            (
                &["on", "--color", "ff0000"],
                LightRequest::On(LightChange {
                    effect: Some(Effect::Solid),
                    color: Some("ff0000".parse().unwrap()),
                    brightness: None,
                }),
            ),
        ] {
            assert_eq!(run_lights(line, Lights::Off).0, request);
        }
    }

    #[test]
    fn the_output_tells_the_lights_of_the_keyboard() {
        let (_, off) = run_lights(&["off"], Lights::Off);
        let off: serde_json::Value = serde_json::from_str(&off).unwrap();
        assert_eq!(off, serde_json::json!({ "power": "off" }));

        let lights = Lights::On {
            effect: Some(Effect::Solid),
            color: Some("ff0000".parse().unwrap()),
            brightness: Some("40".parse().unwrap()),
        };
        let (_, on) = run_lights(&["show"], lights);
        let on: serde_json::Value = serde_json::from_str(&on).unwrap();
        let expected = serde_json::json!({
            "power": "on", "effect": "solid", "color": "ff0000", "brightness": 40
        });
        assert_eq!(on, expected);
    }

    #[test]
    fn incorrect_light_options_are_refused() {
        for line in [
            &[][..],
            &["off", "--color", "ff0000"],
            &["on", "--effect", "disco"],
            &["on", "--color", "red"],
            &["on", "--color", "000000"],
            &["on", "--brightness", "0"],
            &["on", "--brightness", "101"],
        ] {
            let line = [&["stackkey-cli", "lights"], line].concat();
            assert!(Arguments::try_parse_from(line).is_err());
        }
    }

    #[test]
    fn the_guide_shows_each_effect() {
        for effect in Effect::ALL {
            assert!(GUIDE.contains(&format!("| `{effect}` |")), "{effect}");
        }
    }

    #[test]
    fn each_example_in_the_guide_is_a_correct_task() {
        let guide = GUIDE.replace("\r\n", "\n");
        let examples: Vec<&str> = guide
            .split("```json\n")
            .skip(1)
            .filter_map(|part| part.split("```").next())
            .collect();
        assert_eq!(examples.len(), 4);
        // Only the system that a path is for accepts the path.
        let foreign = if cfg!(windows) { "\"/" } else { ":\\\\" };
        for example in examples {
            let task: Task = serde_json::from_str(example).unwrap();
            if !example.contains(foreign) {
                task.validate().unwrap();
            }
        }
    }
}
