use std::{
    fmt::Display,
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
use stackkey_core::{ActionError, Chord, Executor, KeyName, MediaKey, Modifier};
use tauri::AppHandle;

/// Does the steps on this computer.
#[derive(Debug)]
pub struct DesktopExecutor {
    app: AppHandle,
}

impl DesktopExecutor {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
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

    fn wait(&mut self, duration: Duration) {
        thread::sleep(duration);
    }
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
