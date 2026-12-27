use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

use stackkey_core::ScriptLanguage;

/// Runs the script file that the environment variable names.
///
/// The first command makes the output UTF-8. If not, Windows PowerShell uses the
/// old code page of the system. The path is not a part of this text, thus a
/// quotation mark in it has no effect. The last command gives the exit code of
/// the script to StackKey.
const POWERSHELL_START: &str = "[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); \
     & $env:STACKKEY_SCRIPT; \
     if ($?) { exit 0 } elseif ($LASTEXITCODE) { exit $LASTEXITCODE } else { exit 1 }";

/// File name and first bytes that the interpreter needs for a script file.
pub(crate) const fn file_format(language: ScriptLanguage) -> (&'static str, &'static str) {
    match language {
        // Without this mark, Windows PowerShell does not read the file as UTF-8.
        ScriptLanguage::PowerShell => ("script.ps1", "\u{feff}"),
        ScriptLanguage::Shell => ("script.sh", ""),
        ScriptLanguage::AppleScript => ("script.applescript", ""),
        ScriptLanguage::Python => ("script.py", ""),
    }
}

/// Returns the command that runs `file`, or `None` if this computer does not
/// have the interpreter.
pub(crate) fn command(language: ScriptLanguage, file: &Path) -> Option<Command> {
    let folders = folders();
    let mut command = Command::new(find(language, &folders)?);
    match language {
        ScriptLanguage::PowerShell => {
            command
                .args(["-NoLogo", "-NoProfile", "-NonInteractive"])
                // The user wrote this script. The policy applies to files from
                // other sources. A policy from an administrator stays active.
                .args(["-ExecutionPolicy", "Bypass"])
                .args(["-Command", POWERSHELL_START])
                .env("STACKKEY_SCRIPT", file);
        }
        ScriptLanguage::Python => {
            command
                .arg(file)
                .env("PYTHONUTF8", "1")
                // Keep the output that Python wrote before a time limit.
                .env("PYTHONUNBUFFERED", "1");
        }
        ScriptLanguage::Shell | ScriptLanguage::AppleScript => {
            command.arg(file);
        }
    }
    if let Ok(path) = env::join_paths(&folders) {
        command.env("PATH", path);
    }
    Some(command)
}

fn find(language: ScriptLanguage, folders: &[PathBuf]) -> Option<PathBuf> {
    match language {
        ScriptLanguage::PowerShell if cfg!(windows) => {
            let windows = env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
            existing(Path::new(&windows).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        }
        ScriptLanguage::PowerShell => search(folders, &["pwsh"]),
        // On Windows, a bash.exe can be a part of WSL. It cannot read our file.
        ScriptLanguage::Shell if cfg!(windows) => None,
        ScriptLanguage::Shell => {
            existing("/bin/bash".into()).or_else(|| search(folders, &["bash"]))
        }
        ScriptLanguage::AppleScript if cfg!(target_os = "macos") => {
            existing("/usr/bin/osascript".into())
        }
        ScriptLanguage::AppleScript => None,
        ScriptLanguage::Python if cfg!(windows) => search(folders, &["py.exe", "python.exe"]),
        ScriptLanguage::Python => search(folders, &["python3"]),
    }
}

/// Returns the folders in which StackKey and the script look for programs.
///
/// Relative folders are not in this list, because a different program can write
/// to the current folder. On macOS, an app does not get the `PATH` of the
/// terminal. Thus this function adds the folders of Homebrew.
fn folders() -> Vec<PathBuf> {
    let extra: &[&str] = if cfg!(target_os = "macos") {
        &["/opt/homebrew/bin", "/usr/local/bin"]
    } else {
        &[]
    };
    let path = env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<PathBuf> = Vec::new();
    for folder in extra
        .iter()
        .map(PathBuf::from)
        .chain(env::split_paths(&path))
    {
        if folder.is_absolute() && !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    folders
}

fn search(folders: &[PathBuf], names: &[&str]) -> Option<PathBuf> {
    names
        .iter()
        .flat_map(|name| folders.iter().map(move |folder| folder.join(name)))
        .find_map(existing)
}

/// Python from the Microsoft Store is a special link, and a check that follows
/// links does not find it. Thus this check does not follow links.
fn existing(path: PathBuf) -> Option<PathBuf> {
    fs::symlink_metadata(&path)
        .is_ok_and(|data| !data.is_dir())
        .then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_name_wins_and_folders_do_not_count() {
        let directory = tempfile::tempdir().unwrap();
        let [a, b] = ["a", "b"].map(|name| directory.path().join(name));
        fs::create_dir_all(a.join("first")).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(a.join("second"), "").unwrap();
        fs::write(b.join("first"), "").unwrap();
        let folders = [a.clone(), b.clone()];
        assert_eq!(
            search(&folders, &["first", "second"]),
            Some(b.join("first"))
        );
        assert_eq!(search(&folders, &["second"]), Some(a.join("second")));
        assert_eq!(search(&folders, &["third"]), None);
    }

    #[test]
    fn each_interpreter_has_an_absolute_path() {
        for language in ScriptLanguage::ALL {
            if let Some(command) = command(language, Path::new("file")) {
                assert!(Path::new(command.get_program()).is_absolute());
            }
        }
    }
}
