use std::{
    fmt::Display,
    mem,
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use enigo::{
    Direction::{Click, Press, Release},
    Enigo, Key, Keyboard as _, NewConError, Settings,
};
use serde::Serialize;
use stackkey_core::{ActionError, Chord, Executor, KeyName, MediaKey, Modifier, Script};
use stackkey_script::{End, Output, RunError, StopSignal};
use tauri::AppHandle;

/// The text that one script step wrote. Only the window gets it. Do not write it
/// to a log or a file, because it can contain private data.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ScriptReport {
    stdout: String,
    stderr: String,
    cut: bool,
}

impl From<Output> for ScriptReport {
    fn from(output: Output) -> Self {
        Self {
            stdout: output.stdout,
            stderr: output.stderr,
            cut: output.cut,
        }
    }
}

/// Does the steps on this computer.
#[derive(Debug)]
pub struct DesktopExecutor {
    app: AppHandle,
    stop: StopSignal,
    reports: Vec<ScriptReport>,
}

impl DesktopExecutor {
    pub fn new(app: AppHandle, stop: StopSignal) -> Self {
        Self {
            app,
            stop,
            reports: Vec::new(),
        }
    }

    /// Returns one report for each script step that ran, in sequence. Then the
    /// list is empty for the next task.
    pub fn take_reports(&mut self) -> Vec<ScriptReport> {
        mem::take(&mut self.reports)
    }

    /// Runs `action` on the main thread and waits for its result. On macOS, only
    /// the main thread can prepare synthetic key presses.
    fn with_keyboard(
        &self,
        action: impl FnOnce(&mut Enigo) -> enigo::InputResult<()> + Send + 'static,
    ) -> Result<(), ActionError> {
        let (sender, receiver) = mpsc::sync_channel(1);
        self.app
            .run_on_main_thread(move || {
                let result = Enigo::new(&Settings::default())
                    .map_err(|error| connection_error(&error))
                    .and_then(|mut keyboard| action(&mut keyboard).map_err(system));
                // There is no receiver only when the app closes.
                let _ = sender.send(result);
            })
            .map_err(system)?;
        receiver.recv().map_err(|_| ActionError::Closing)?
    }
}

fn connection_error(error: &NewConError) -> ActionError {
    match error {
        NewConError::NoPermission => ActionError::NoPermission,
        other => system(other),
    }
}

/// Keeps the message of the operating system or of a library.
fn system(error: impl Display) -> ActionError {
    ActionError::System(error.to_string())
}

impl Executor for DesktopExecutor {
    fn shortcut(&mut self, chord: &Chord) -> Result<(), ActionError> {
        let modifiers: Vec<Key> = chord.modifiers.iter().copied().map(modifier).collect();
        let key = main_key(chord.key);
        self.with_keyboard(move |keyboard| {
            let pressed = modifiers
                .iter()
                .try_for_each(|modifier| keyboard.key(*modifier, Press))
                .and_then(|()| keyboard.key(key, Click));
            // Always release all modifiers, also after a failure. If Ctrl stays
            // pressed, the user cannot use the keyboard.
            let released = modifiers
                .iter()
                .rev()
                .map(|modifier| keyboard.key(*modifier, Release))
                .fold(Ok(()), Result::and);
            pressed.and(released)
        })
    }

    fn type_text(&mut self, text: &str) -> Result<(), ActionError> {
        let text = text.to_owned();
        self.with_keyboard(move |keyboard| keyboard.text(&text))
    }

    fn media(&mut self, key: MediaKey) -> Result<(), ActionError> {
        let key = match key {
            MediaKey::PlayPause => Key::MediaPlayPause,
            MediaKey::Next => Key::MediaNextTrack,
            MediaKey::Previous => Key::MediaPrevTrack,
            MediaKey::Mute => Key::VolumeMute,
            MediaKey::VolumeUp => Key::VolumeUp,
            MediaKey::VolumeDown => Key::VolumeDown,
        };
        self.with_keyboard(move |keyboard| keyboard.key(key, Click))
    }

    fn open_url(&mut self, url: &str) -> Result<(), ActionError> {
        open::that_detached(url).map_err(system)
    }

    fn open_path(&mut self, path: &Path) -> Result<(), ActionError> {
        if !path.exists() {
            return Err(ActionError::NotFound(path.display().to_string()));
        }
        open::that_detached(path).map_err(system)
    }

    fn run_program(&mut self, program: &Path, args: &[String]) -> Result<(), ActionError> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| system(format_args!("{}: {error}", program.display())))?;
        // The standard library does not wait for a program automatically. Without
        // this thread, a completed program stays as a zombie process on macOS
        // and Linux.
        thread::spawn(move || child.wait());
        Ok(())
    }

    fn run_script(&mut self, script: &Script) -> Result<(), ActionError> {
        let run = match stackkey_script::run(script, &self.stop) {
            Ok(run) => run,
            Err(error) => {
                self.reports.push(ScriptReport::default());
                return Err(match error {
                    RunError::NoInterpreter(language) => ActionError::NoInterpreter(language),
                    RunError::Io(error) => system(error),
                });
            }
        };
        self.reports.push(run.output.into());
        script_result(run.end, script)
    }

    fn wait(&mut self, duration: Duration) -> Result<(), ActionError> {
        if self.stop.wait(duration) {
            Err(ActionError::Stopped)
        } else {
            Ok(())
        }
    }

    fn is_stopped(&self) -> bool {
        self.stop.wait(Duration::ZERO)
    }
}

const fn script_result(end: End, script: &Script) -> Result<(), ActionError> {
    Err(match end {
        End::Exited(0) => return Ok(()),
        End::Exited(code) => ActionError::ScriptFailed(code),
        End::Killed => ActionError::ScriptKilled,
        End::TimedOut => ActionError::ScriptTimeout(script.timeout_seconds),
        End::Stopped => ActionError::Stopped,
    })
}

const fn modifier(modifier: Modifier) -> Key {
    match modifier {
        Modifier::Primary if cfg!(target_os = "macos") => Key::Meta,
        Modifier::Primary | Modifier::Control => Key::Control,
        Modifier::Alt => Key::Alt,
        Modifier::Shift => Key::Shift,
        Modifier::Meta => Key::Meta,
    }
}

const fn main_key(key: KeyName) -> Key {
    match key {
        KeyName::Character(c) => Key::Unicode(c.to_ascii_lowercase()),
        KeyName::Function(1) => Key::F1,
        KeyName::Function(2) => Key::F2,
        KeyName::Function(3) => Key::F3,
        KeyName::Function(4) => Key::F4,
        KeyName::Function(5) => Key::F5,
        KeyName::Function(6) => Key::F6,
        KeyName::Function(7) => Key::F7,
        KeyName::Function(8) => Key::F8,
        KeyName::Function(9) => Key::F9,
        KeyName::Function(10) => Key::F10,
        KeyName::Function(11) => Key::F11,
        // KeyName permits only F1 to F12.
        KeyName::Function(_) => Key::F12,
        KeyName::Enter => Key::Return,
        KeyName::Tab => Key::Tab,
        KeyName::Space => Key::Space,
        KeyName::Escape => Key::Escape,
        KeyName::Backspace => Key::Backspace,
        KeyName::Delete => Key::Delete,
        KeyName::ArrowUp => Key::UpArrow,
        KeyName::ArrowDown => Key::DownArrow,
        KeyName::ArrowLeft => Key::LeftArrow,
        KeyName::ArrowRight => Key::RightArrow,
        KeyName::Home => Key::Home,
        KeyName::End => Key::End,
        KeyName::PageUp => Key::PageUp,
        KeyName::PageDown => Key::PageDown,
    }
}

#[cfg(test)]
mod tests {
    use stackkey_core::ScriptLanguage;

    use super::*;

    #[test]
    fn only_exit_code_zero_is_a_success() {
        let script = Script {
            language: ScriptLanguage::Python,
            source: "a".into(),
            timeout_seconds: 7,
        };
        for (end, result) in [
            (End::Exited(0), Ok(())),
            (End::Exited(2), Err(ActionError::ScriptFailed(2))),
            (End::Killed, Err(ActionError::ScriptKilled)),
            (End::TimedOut, Err(ActionError::ScriptTimeout(7))),
            (End::Stopped, Err(ActionError::Stopped)),
        ] {
            assert_eq!(script_result(end, &script), result);
        }
    }

    #[test]
    fn a_letter_does_not_add_shift_to_a_shortcut() {
        assert_eq!(main_key(KeyName::Character('C')), Key::Unicode('c'));
        assert_eq!(main_key(KeyName::Character('5')), Key::Unicode('5'));
    }

    #[test]
    fn each_function_key_has_its_own_code() {
        for number in 1..=12 {
            let key = main_key(KeyName::Function(number));
            assert_eq!(format!("{key:?}"), format!("F{number}"));
        }
    }

    #[test]
    fn the_primary_modifier_is_command_on_macos_and_control_on_others() {
        let expected = if cfg!(target_os = "macos") {
            Key::Meta
        } else {
            Key::Control
        };
        assert_eq!(modifier(Modifier::Primary), expected);
        assert_eq!(modifier(Modifier::Control), Key::Control);
    }
}
