//! Command line of `StackKey` for AI agents and scripts.
//!
//! It shows the tasks and proposes changes. The user approves or rejects each change of a
//! task in the app. It can run a saved task, because the user already approved it.
//!
//! It also changes the settings of the app and the lights of the keyboard. This needs no
//! approval, because the user can easily change them back.
//!
//! The program itself is in `src-tauri/src/bin`, because Tauri puts only the
//! programs of that package in the installer.

mod app;
mod ask;
mod input;
mod options;

use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    thread,
    time::{Duration, Instant},
};

use clap::{Parser, Subcommand, ValueEnum};
use serde::Serialize;
use stackkey_core::{
    Answer, Decision, Inbox, Mailbox, PadKey, ProposalError, ProposalStatus, Request, Store,
    StoreError,
};
use stackkey_device::{Device, Effect, LightRequest, Lights, LightsError};
use thiserror::Error;

use crate::{
    app::Window,
    options::{KeyboardCommand, KeyboardReport, LightsCommand, SettingsCommand},
};

/// The instructions for the agent. `stackkey-cli guide` prints them.
const GUIDE: &str = include_str!("../guide.md");

/// Time between two checks for the answer of the user.
const POLL: Duration = Duration::from_millis(250);

#[derive(Debug, Parser)]
#[command(
    name = "stackkey-cli",
    version,
    about = "Shows the tasks of the StackKey keys and proposes changes. The user approves each change in the app. Also runs tasks, and controls the lights and the settings.",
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
    /// Run the saved task of a key, the same as a key press, and wait for its end
    Run {
        /// The key that has the task
        key: Key,
        /// Maximum time to wait. The task continues after this time
        #[arg(long, value_name = "SECONDS", default_value_t = 60)]
        wait: u32,
    },
    /// Stop the task that runs now
    Stop,
    /// Read or change the settings of the app, without a question to the user
    #[command(subcommand)]
    Settings(SettingsCommand),
    /// Read the status of the keyboard, or open its setup for the user
    #[command(subcommand)]
    Keyboard(KeyboardCommand),
    /// Read or set the lights of the keyboard, without a question to the user
    #[command(subcommand)]
    Lights(LightsCommand),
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

/// How a proposal or a task ended. The exit code tells the same as the JSON output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Outcome {
    Approved,
    Rejected,
    Pending,
    Unknown,
    Done,
    Running,
    Failed,
}

impl Outcome {
    /// The guide contains these numbers. Code 1 is an error and code 2 is an
    /// incorrect command line.
    const fn exit_code(self) -> u8 {
        match self {
            Self::Approved | Self::Done => 0,
            Self::Rejected => 3,
            Self::Pending | Self::Running => 4,
            Self::Unknown => 5,
            Self::Failed => 6,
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

/// How the task of the `run` command ended.
#[derive(Debug, Serialize)]
struct TaskReport {
    status: Outcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

/// What the program needs from the computer. The tests simulate it.
trait Computer {
    /// Starts the app if it does not run.
    fn open_app(&self, window: Window) -> std::io::Result<()>;
    /// Sends a request to the keyboard.
    fn lights(&self, request: LightRequest) -> Result<Lights, LightsError>;
    /// Finds the keyboard.
    fn keyboard(&self) -> Option<Device>;
}

struct Desktop;

impl Computer for Desktop {
    fn open_app(&self, window: Window) -> std::io::Result<()> {
        app::open(window)
    }

    fn lights(&self, request: LightRequest) -> Result<Lights, LightsError> {
        stackkey_device::request_lights(request)
    }

    fn keyboard(&self) -> Option<Device> {
        stackkey_device::connected()
    }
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
    #[error(transparent)]
    Ask(#[from] ask::AskError),
    /// The app explains the cause in the language of the user.
    #[error("{0}")]
    App(String),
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
                &Desktop,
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

/// Runs one command.
fn execute(
    command: Command,
    directory: &Path,
    stdin: &mut impl Read,
    out: &mut impl Write,
    computer: &impl Computer,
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
            if let Err(error) = computer.open_app(Window::Shown) {
                eprintln!("warning: cannot open StackKey ({error}). Ask the user to open it.");
            }
            let limit = Duration::from_secs(u64::from(wait));
            let status = wait_for_answer(&inbox, proposal.id(), limit);
            report(out, proposal.id(), status)
        }
        Command::Status { id } => report(out, &id, Inbox::new(directory).status(&id)),
        Command::Lights(command) => {
            let request = match command {
                LightsCommand::Effects => {
                    print(out, &Effect::ALL.map(Effect::features))?;
                    return Ok(0);
                }
                LightsCommand::Show => LightRequest::Read,
                LightsCommand::Off => LightRequest::Off,
                LightsCommand::On(options) => LightRequest::On(options.into()),
            };
            print(out, &computer.lights(request)?)?;
            Ok(0)
        }
        Command::Run { key, wait } => {
            let request = Request::RunTask { key: key.into() };
            let limit = Duration::from_secs(u64::from(wait));
            let answer = ask::ask(&Mailbox::new(directory), &request, limit, computer)?;
            let (status, message) = match answer {
                None => (Outcome::Running, None),
                Some(Answer::Failed { message }) => (Outcome::Failed, Some(message)),
                Some(_) => (Outcome::Done, None),
            };
            print(out, &TaskReport { status, message })?;
            Ok(status.exit_code())
        }
        Command::Stop => {
            let mailbox = Mailbox::new(directory);
            ask::ask_quickly(&mailbox, &Request::StopTask, computer)?;
            let status = Outcome::Done;
            print(
                out,
                &TaskReport {
                    status,
                    message: None,
                },
            )?;
            Ok(0)
        }
        Command::Settings(command) => {
            let change = command.into();
            let request = Request::Settings { change };
            match ask::ask_quickly(&Mailbox::new(directory), &request, computer)? {
                Answer::Settings { settings } => print(out, &settings)?,
                Answer::Failed { message } => return Err(CliError::App(message)),
                Answer::Done => {}
            }
            Ok(0)
        }
        Command::Keyboard(KeyboardCommand::Show) => {
            print(out, &KeyboardReport::from(computer.keyboard()))?;
            Ok(0)
        }
        Command::Keyboard(KeyboardCommand::Setup) => {
            let mailbox = Mailbox::new(directory);
            ask::ask_quickly(&mailbox, &Request::ShowSetup, computer)?;
            print(out, &KeyboardReport::from(computer.keyboard()))?;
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
    use std::cell::{Cell, RefCell};

    use clap::CommandFactory as _;
    use stackkey_core::{Config, LightMode, ModelLight, Settings, SettingsChange, Task};
    use stackkey_device::{Direction, Layout, LightChange, Model, Style};

    use super::*;

    const TASK: &str = r#"{"name":"New","steps":[{"type":"wait","ms":1}]}"#;

    type Fake<'a, Input, Output> = RefCell<Box<dyn FnMut(Input) -> Output + 'a>>;

    /// A computer that permits only what the test expects.
    struct FakeComputer<'a> {
        open_app: Fake<'a, Window, std::io::Result<()>>,
        lights: Fake<'a, LightRequest, Result<Lights, LightsError>>,
        keyboard: Option<Device>,
    }

    impl Default for FakeComputer<'_> {
        fn default() -> Self {
            Self {
                open_app: RefCell::new(Box::new(|_| panic!("unexpected start of the app"))),
                lights: RefCell::new(Box::new(|_| panic!("unexpected use of the lights"))),
                keyboard: None,
            }
        }
    }

    impl Computer for FakeComputer<'_> {
        fn open_app(&self, window: Window) -> std::io::Result<()> {
            self.open_app.borrow_mut()(window)
        }

        fn lights(&self, request: LightRequest) -> Result<Lights, LightsError> {
            self.lights.borrow_mut()(request)
        }

        fn keyboard(&self) -> Option<Device> {
            self.keyboard
        }
    }

    /// Runs a command line that can show the window. Returns the exit code and the output.
    fn run(
        directory: &Path,
        line: &[&str],
        stdin: &str,
        mut show_app: impl FnMut() -> std::io::Result<()>,
    ) -> Result<(u8, String), CliError> {
        let computer = FakeComputer {
            open_app: RefCell::new(Box::new(|window| {
                assert_eq!(window, Window::Shown);
                show_app()
            })),
            ..FakeComputer::default()
        };
        run_on(&computer, directory, line, stdin)
    }

    fn run_on(
        computer: &FakeComputer<'_>,
        directory: &Path,
        line: &[&str],
        stdin: &str,
    ) -> Result<(u8, String), CliError> {
        let line = [&["stackkey-cli"], line].concat();
        let command = Arguments::try_parse_from(line).unwrap().command;
        let mut out = Vec::new();
        let code = execute(
            command,
            directory,
            &mut stdin.as_bytes(),
            &mut out,
            computer,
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
        let sent = Cell::new(None);
        let computer = FakeComputer {
            lights: RefCell::new(Box::new(|request| {
                sent.set(Some(request));
                Ok(answer)
            })),
            ..FakeComputer::default()
        };
        let line = [&["lights"], line].concat();
        let (code, out) = run_on(&computer, Path::new("unused"), &line, "").unwrap();
        assert_eq!(code, 0);
        (sent.get().unwrap(), out)
    }

    /// Runs a command line while the app answers its request. Returns the request, the exit
    /// code and the output.
    fn run_with_app(
        line: &[&str],
        answer: Option<&Answer>,
    ) -> (Request, Result<(u8, String), CliError>) {
        let directory = tempfile::tempdir().unwrap();
        let mailbox = Mailbox::new(directory.path());
        thread::scope(|scope| {
            let app = scope.spawn(|| {
                let start = Instant::now();
                loop {
                    if let Some((id, request)) = mailbox.take_requests().pop() {
                        if let Some(answer) = answer {
                            mailbox.answer(&id, answer).unwrap();
                        }
                        return request;
                    }
                    assert!(start.elapsed() < Duration::from_secs(10));
                    thread::sleep(Duration::from_millis(5));
                }
            });
            let result = run_on(&FakeComputer::default(), directory.path(), line, "");
            (app.join().unwrap(), result)
        })
    }

    #[test]
    fn an_agent_runs_and_stops_a_saved_task() {
        let message = "Step 1 failed".to_owned();
        for (answer, code, output) in [
            (
                Some(Answer::Done),
                0,
                serde_json::json!({ "status": "done" }),
            ),
            (
                Some(Answer::Failed { message }),
                6,
                serde_json::json!({ "status": "failed", "message": "Step 1 failed" }),
            ),
            (None, 4, serde_json::json!({ "status": "running" })),
        ] {
            let line = ["run", "c", "--wait", "1"];
            let (request, result) = run_with_app(&line, answer.as_ref());
            assert_eq!(request, Request::RunTask { key: PadKey::C });
            let (exit, out) = result.unwrap();
            let out: serde_json::Value = serde_json::from_str(&out).unwrap();
            assert_eq!((exit, out), (code, output));
        }
        let (request, result) = run_with_app(&["stop"], Some(&Answer::Done));
        assert_eq!(request, Request::StopTask);
        assert_eq!(field(&result.unwrap().1, "status"), "done");
    }

    #[test]
    fn an_agent_reads_and_changes_the_settings() {
        let light = |mode, hue: Option<u16>| {
            let hue = hue.map(|degrees| degrees.try_into().unwrap());
            Some(ModelLight { mode, hue })
        };
        let settings = Settings {
            language: "tr".into(),
            autostart: true,
            sound: false,
            model_light: ModelLight::default(),
        };
        let answer = Answer::Settings { settings };
        for (line, change) in [
            (&["show"][..], SettingsChange::default()),
            (
                &[
                    "set",
                    "--language",
                    "tr",
                    "--autostart",
                    "on",
                    "--sound",
                    "off",
                ],
                SettingsChange {
                    language: Some("tr".into()),
                    autostart: Some(true),
                    sound: Some(false),
                    model_light: None,
                },
            ),
            (
                &["set", "--model-light", "white"],
                SettingsChange {
                    model_light: light(LightMode::Single, None),
                    ..SettingsChange::default()
                },
            ),
            (
                &["set", "--model-light", "120"],
                SettingsChange {
                    model_light: light(LightMode::Single, Some(120)),
                    ..SettingsChange::default()
                },
            ),
            (
                &["set", "--model-light", "cycle"],
                SettingsChange {
                    model_light: light(LightMode::Cycle, Some(200)),
                    ..SettingsChange::default()
                },
            ),
        ] {
            let line = [&["settings"], line].concat();
            let (request, result) = run_with_app(&line, Some(&answer));
            assert_eq!(request, Request::Settings { change });
            let (code, out) = result.unwrap();
            assert_eq!((code, field(&out, "language").as_str()), (0, "tr"));
        }

        let message = "no such language".to_owned();
        let line = ["settings", "set", "--language", "xx"];
        let (_, result) = run_with_app(&line, Some(&Answer::Failed { message }));
        assert_eq!(result.unwrap_err().to_string(), "no such language");
    }

    #[test]
    fn an_agent_reads_the_status_of_the_keyboard() {
        let device = Device {
            model: Some(Model::V2),
            layout: Layout::StackKey,
            outdated: true,
        };
        for (keyboard, expected) in [
            (None, serde_json::json!({ "connected": false })),
            (
                Some(device),
                serde_json::json!({
                    "connected": true,
                    "model": "v2",
                    "layout": "stackkey",
                    "outdated": true
                }),
            ),
        ] {
            let computer = FakeComputer {
                keyboard,
                ..FakeComputer::default()
            };
            let line = ["keyboard", "show"];
            let (code, out) = run_on(&computer, Path::new("unused"), &line, "").unwrap();
            let out: serde_json::Value = serde_json::from_str(&out).unwrap();
            assert_eq!((code, out), (0, expected));
        }
        let (request, result) = run_with_app(&["keyboard", "setup"], Some(&Answer::Done));
        assert_eq!(request, Request::ShowSetup);
        assert_eq!(result.unwrap().0, 0);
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
                    brightness: Some("40".parse().unwrap()),
                    ..LightChange::default()
                }),
            ),
            // A color without an effect must be visible.
            (
                &["on", "--color", "ff0000"],
                LightRequest::On(LightChange {
                    effect: Some(Effect::Solid),
                    color: Some("ff0000".parse().unwrap()),
                    ..LightChange::default()
                }),
            ),
            // The options without an effect are for the current effect.
            (
                &["on", "--color", "ff0000", "--speed", "2"],
                LightRequest::On(LightChange {
                    style: Style {
                        speed: Some("2".parse().unwrap()),
                        ..Style::default()
                    },
                    color: Some("ff0000".parse().unwrap()),
                    ..LightChange::default()
                }),
            ),
            (
                &[
                    "on",
                    "--effect",
                    "gradient",
                    "--range",
                    "1",
                    "--direction",
                    "reverse",
                ],
                LightRequest::On(LightChange {
                    effect: Some(Effect::Gradient),
                    style: Style {
                        range: Some("1".parse().unwrap()),
                        direction: Some(Direction::Reverse),
                        ..Style::default()
                    },
                    ..LightChange::default()
                }),
            ),
            (
                &["on", "--random-colors", "off"],
                LightRequest::On(LightChange {
                    style: Style {
                        random_colors: Some(false),
                        ..Style::default()
                    },
                    ..LightChange::default()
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
            style: Style::default(),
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
    fn an_agent_can_find_all_effects_without_a_keyboard() {
        let line = ["lights", "effects"];
        let (code, out) = run_on(&FakeComputer::default(), Path::new("unused"), &line, "").unwrap();
        assert_eq!(code, 0);
        let effects: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(effects[4]["name"], "snake");
        assert_eq!(effects[4]["speeds"], 3);

        let help = Arguments::try_parse_from(["stackkey-cli", "lights", "on", "--help"]);
        let help = help.unwrap_err().to_string();
        for effect in Effect::ALL {
            assert!(help.contains(effect.name()), "{effect}");
        }
    }

    #[test]
    fn incorrect_options_are_refused() {
        for line in [
            &["lights"][..],
            &["lights", "off", "--color", "ff0000"],
            &["lights", "on", "--effect", "disco"],
            &["lights", "on", "--color", "red"],
            &["lights", "on", "--color", "000000"],
            &["lights", "on", "--brightness", "0"],
            &["lights", "on", "--brightness", "101"],
            &["lights", "on", "--speed", "5"],
            &["lights", "on", "--direction", "left"],
            &["lights", "on", "--range", "0"],
            &["lights", "on", "--random-colors"],
            &["settings", "set"],
            &["settings", "set", "--sound", "yes"],
            &["settings", "set", "--model-light", "360"],
            &["settings", "set", "--model-light", "red"],
        ] {
            let line = [&["stackkey-cli"], line].concat();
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
