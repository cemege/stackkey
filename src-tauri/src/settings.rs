//! Reads and changes the settings, for the window and for the command line.

use stackkey_core::{Settings, SettingsChange};
use tauri::{AppHandle, Manager as _};
use tauri_plugin_autostart::ManagerExt as _;

use crate::{state::AppState, tray::TrayMenu};

/// Returns all settings.
pub fn read(app: &AppHandle) -> Settings {
    let config = app.state::<AppState>().config();
    Settings {
        language: config.language().to_owned(),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        sound: config.sound(),
        model_light: config.model_light(),
    }
}

/// Changes the settings and returns all of them.
pub fn change(app: &AppHandle, change: SettingsChange) -> Result<Settings, String> {
    let state = app.state::<AppState>();
    let new_language = change.language.is_some();
    let autostart = change.autostart;
    state.save_settings(change)?;
    if new_language {
        app.state::<TrayMenu>()
            .translate(&state.language())
            .map_err(|error| error.to_string())?;
    }
    if let Some(enabled) = autostart {
        let autolaunch = app.autolaunch();
        // Windows returns an error if there is no entry to remove.
        if enabled != autolaunch.is_enabled().unwrap_or(!enabled) {
            if enabled {
                autolaunch.enable()
            } else {
                autolaunch.disable()
            }
            .map_err(|error| error.to_string())?;
        }
    }
    Ok(read(app))
}
