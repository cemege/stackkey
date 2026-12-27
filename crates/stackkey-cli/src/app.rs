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

/// Shows the window of the app, which then reads the proposals. Starts the app
/// if it does not run.
pub fn show() -> io::Result<()> {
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
        open.arg(bundle);
        open
    } else {
        Command::new(program.with_file_name(format!("stackkey{}", env::consts::EXE_SUFFIX)))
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
}
