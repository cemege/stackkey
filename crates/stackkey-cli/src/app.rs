use std::{
    env, io,
    path::PathBuf,
    process::{Command, Stdio},
};

/// The same as `identifier` in `src-tauri/tauri.conf.json`.
const IDENTIFIER: &str = "dev.cemege.stackkey";

/// The directory that Tauri gives to the app as `app_config_dir`.
pub fn config_directory() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join(IDENTIFIER))
}

/// The argument that starts the app without its window. The same as in `src-tauri/src/main.rs`.
const HIDDEN_FLAG: &str = "--hidden";

/// If the app must show its window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Window {
    /// The app shows the window, which then reads the proposals.
    Shown,
    /// The window stays as it is, or closed if the app does not run.
    Unchanged,
}

/// Starts the app if it does not run.
pub fn open(window: Window) -> io::Result<()> {
    let hidden = window == Window::Unchanged;
    let program = env::current_exe()?;
    let mut command = if cfg!(target_os = "macos") {
        // `open` starts the app independently of the terminal. Otherwise macOS
        // asks for the accessibility permission for the terminal.
        let program = program.canonicalize()?;
        let bundle = program
            .ancestors()
            .find(|path| path.extension().is_some_and(|ext| ext == "app"))
            .ok_or(io::ErrorKind::NotFound)?;
        let mut open = Command::new("/usr/bin/open");
        if hidden {
            open.arg("-g");
        }
        open.arg(bundle);
        if hidden {
            open.args(["--args", HIDDEN_FLAG]);
        }
        open
    } else {
        let name = format!("stackkey{}", env::consts::EXE_SUFFIX);
        let mut app = Command::new(program.with_file_name(name));
        app.args(hidden.then_some(HIDDEN_FLAG));
        app
    };
    // An agent can end all processes of its command. The app must continue.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_uses_the_same_identifier() {
        let config = include_str!("../../../src-tauri/tauri.conf.json");
        let config: serde_json::Value = serde_json::from_str(config).unwrap();
        assert_eq!(config["identifier"], IDENTIFIER);
    }

    #[test]
    fn the_app_knows_the_argument_for_a_hidden_start() {
        let main = include_str!("../../../src-tauri/src/main.rs");
        assert!(main.contains(&format!("HIDDEN_FLAG: &str = \"{HIDDEN_FLAG}\"")));
    }
}
