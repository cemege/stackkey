// The Tauri macro gives the arguments by value.
#![expect(clippy::needless_pass_by_value, reason = "required by tauri::command")]

use std::env;

use serde::Serialize;
use stackkey_core::{Config, Decision, PadKey, Proposal, Task};
use stackkey_device::Device;
use tauri::{AppHandle, Manager as _, State};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_dialog::DialogExt as _;

use crate::{
    firmware,
    flasher::{Flasher, Job},
    state::AppState,
    tray::TrayMenu,
    worker::Worker,
};

/// All data that the window needs at its start.
#[derive(Debug, Serialize)]
pub struct Snapshot {
    config: Config,
    notices: Vec<String>,
    autostart: bool,
    device: Option<Device>,
    macos: bool,
    /// The path of the command line for AI agents.
    cli: Option<String>,
}

#[tauri::command(async)]
pub fn get_state(app: AppHandle, state: State<'_, AppState>) -> Snapshot {
    Snapshot {
        config: state.config(),
        notices: state.notices(),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        device: stackkey_device::connected(),
        macos: cfg!(target_os = "macos"),
        cli: cli_path(),
    }
}

/// The installer puts the command line next to the app.
fn cli_path() -> Option<String> {
    let name = format!("stackkey-cli{}", env::consts::EXE_SUFFIX);
    let path = env::current_exe().ok()?.with_file_name(name);
    path.is_file().then(|| path.display().to_string())
}

#[tauri::command(async)]
pub fn save_task(state: State<'_, AppState>, key: PadKey, task: Task) -> Result<(), String> {
    state.save_task(key, task)
}

/// Runs the saved task of a key. The window cannot send steps. Thus the app runs
/// only steps that it validated and saved.
#[tauri::command]
pub fn run_key(worker: State<'_, Worker>, key: PadKey) {
    worker.request(key);
}

/// Stops the task that runs now. Does nothing if there is no such task.
#[tauri::command]
pub fn stop_task(worker: State<'_, Worker>) {
    worker.stop();
}

/// Opens the file dialog of the system and returns the path of the file.
#[tauri::command(async)]
pub fn pick_path(app: AppHandle, state: State<'_, AppState>) -> Result<Option<String>, String> {
    app.dialog()
        .file()
        .blocking_pick_file()
        .map(|file| {
            let path = file.into_path().map_err(|error| error.to_string())?;
            path.into_os_string()
                .into_string()
                .map_err(|_| state.language().text("error.unreadablePath").to_owned())
        })
        .transpose()
}

#[tauri::command(async)]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    let autostart = app.autolaunch();
    if enabled {
        autostart.enable()
    } else {
        autostart.disable()
    }
    .map_err(|error| error.to_string())
}

/// Saves the language and changes the texts of the tray menu.
#[tauri::command(async)]
pub fn set_language(
    state: State<'_, AppState>,
    menu: State<'_, TrayMenu>,
    tag: &str,
) -> Result<(), String> {
    state.save_language(tag)?;
    menu.translate(&state.language())
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn open_firmware_folder(app: AppHandle) -> Result<(), String> {
    let directory = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("firmware");
    firmware::export(&directory).map_err(|error| error.to_string())?;
    open::that_detached(directory).map_err(|error| error.to_string())
}

/// Starts to write firmware to the pad. The app sends the progress as events. The
/// window selects only the model and the layout, and cannot send a file.
#[tauri::command]
pub fn start_flash(app: AppHandle, flasher: State<'_, Flasher>, job: Job) -> Result<(), String> {
    flasher.start(&app, job).map_err(|error| error.to_string())
}

/// Stops the flash if it did not start to write.
#[tauri::command]
pub fn cancel_flash(flasher: State<'_, Flasher>) {
    flasher.cancel();
}

/// Returns the proposals of other programs that wait for an answer.
#[tauri::command(async)]
pub fn show_proposals(state: State<'_, AppState>) -> Vec<Proposal> {
    state.show_proposals()
}

/// Approves or rejects a proposal. The window sends only its identifier, thus
/// the app saves the same task that it gave to the window.
#[tauri::command(async)]
pub fn answer_proposal(
    state: State<'_, AppState>,
    id: &str,
    decision: Decision,
) -> Result<(), String> {
    state.answer_proposal(id, decision)
}
