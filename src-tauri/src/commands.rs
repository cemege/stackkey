// The Tauri macro gives the arguments by value.
#![expect(clippy::needless_pass_by_value, reason = "required by tauri::command")]

use serde::Serialize;
use stackkey_core::{Config, PadKey, Task};
use tauri::{AppHandle, Manager as _, State};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_dialog::DialogExt as _;

use crate::{
    device::{self, Device},
    firmware,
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
}

#[tauri::command(async)]
pub fn get_state(app: AppHandle, state: State<'_, AppState>) -> Snapshot {
    Snapshot {
        config: state.config(),
        notices: state.notices(),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        device: device::connected(),
        macos: cfg!(target_os = "macos"),
    }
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
