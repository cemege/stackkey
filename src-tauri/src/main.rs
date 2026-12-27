//! Desktop app that gives each key of The Key a task.

// Without this a console window opens next to the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod device;
mod executor;
mod firmware;
mod pad;
mod state;
mod tray;
mod worker;

use std::process::ExitCode;

use tauri::{Manager as _, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

/// Passed by the autostart entry, so that signing in does not open a window.
const HIDDEN_FLAG: &str = "--gizli";

fn main() -> ExitCode {
    let result = tauri::Builder::default()
        // Must come first: a second launch only brings this one forward.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            tray::show_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN_FLAG]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(pad::plugin())
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::save_task,
            commands::run_key,
            commands::pick_path,
            commands::set_autostart,
            commands::open_firmware_folder,
        ])
        .setup(|app| {
            let handle = app.handle();
            app.manage(state::AppState::load(handle)?);
            app.manage(worker::Worker::start(handle.clone())?);
            pad::register(handle);
            tray::create(handle)?;
            if std::env::args().any(|arg| arg == HIDDEN_FLAG)
                && let Some(window) = app.get_webview_window("main")
            {
                window.hide()?;
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window keeps the keys working; Quit is in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if let Err(error) = window.hide() {
                    log::warn!("could not hide the window: {error}");
                }
            }
        })
        .build(tauri::generate_context!());

    match result {
        Ok(app) => {
            app.run(|app, event| {
                // Clicking the Dock icon brings back a closed window.
                #[cfg(target_os = "macos")]
                if let tauri::RunEvent::Reopen { .. } = event {
                    tray::show_window(app);
                }
                #[cfg(not(target_os = "macos"))]
                let _ = (app, event);
            });
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("StackKey başlatılamadı: {error}");
            ExitCode::FAILURE
        }
    }
}
