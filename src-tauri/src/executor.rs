use std::{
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
use stackkey_core::{Chord, Executor, KeyName, MediaKey, Modifier};
use tauri::AppHandle;

/// Carries out steps on the real computer.
#[derive(Debug)]
pub struct DesktopExecutor {
    app: AppHandle,
}

impl DesktopExecutor {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }

    /// Runs `action` on the main thread and waits for its result. macOS allows
    /// synthetic keyboard input to be prepared only there.
    fn with_keyboard(
        &self,
        action: impl FnOnce(&mut Enigo) -> enigo::InputResult<()> + Send + 'static,
    ) -> Result<(), String> {
        let (sender, receiver) = mpsc::sync_channel(1);
        self.app
            .run_on_main_thread(move || {
                let result = Enigo::new(&Settings::default())
                    .map_err(|error| describe(&error))
                    .and_then(|mut keyboard| {
                        action(&mut keyboard).map_err(|error| error.to_string())
                    });
                // The receiver is gone only when the app is shutting down.
                let _ = sender.send(result);
            })
            .map_err(|error| error.to_string())?;
        receiver
            .recv()
            .map_err(|_| "uygulama kapanıyor".to_owned())?
    }
}

fn describe(error: &NewConError) -> String {
    match error {
        NewConError::NoPermission => {
            "macOS izin vermedi. Sistem Ayarları > Gizlilik ve Güvenlik > \
             Erişilebilirlik bölümünden StackKey'i aç."
                .into()
        }
        other => other.to_string(),
    }
}

impl Executor for DesktopExecutor {
    fn shortcut(&mut self, chord: &Chord) -> Result<(), String> {
        let modifiers: Vec<Key> = chord.modifiers.iter().copied().map(modifier).collect();
        let key = main_key(chord.key);
        self.with_keyboard(move |keyboard| {
            let pressed = modifiers
                .iter()
                .try_for_each(|modifier| keyboard.key(*modifier, Press))
                .and_then(|()| keyboard.key(key, Click));
            // Always let go of every modifier, even after a failure: a stuck
            // Ctrl would make the real keyboard unusable.
            let released = modifiers
                .iter()
                .rev()
                .map(|modifier| keyboard.key(*modifier, Release))
                .fold(Ok(()), Result::and);
            pressed.and(released)
        })
    }

    fn type_text(&mut self, text: &str) -> Result<(), String> {
        let text = text.to_owned();
        self.with_keyboard(move |keyboard| keyboard.text(&text))
    }

    fn media(&mut self, key: MediaKey) -> Result<(), String> {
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

    fn open_url(&mut self, url: &str) -> Result<(), String> {
        open::that_detached(url).map_err(|error| error.to_string())
    }

    fn open_path(&mut self, path: &Path) -> Result<(), String> {
        if !path.exists() {
            return Err(format!("{} bulunamadı", path.display()));
        }
        open::that_detached(path).map_err(|error| error.to_string())
    }

    fn run_program(&mut self, program: &Path, args: &[String]) -> Result<(), String> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("{}: {error}", program.display()))?;
        // std never reaps children by itself; without this every finished
        // program would stay behind as a zombie on macOS and Linux.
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
        // KeyName only ever holds F1 to F12.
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
