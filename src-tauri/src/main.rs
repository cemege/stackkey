//! Desktop app that gives a task to each key of The Key.

// Without this line, Windows opens a console window together with the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod device;
mod executor;
mod firmware;
mod language;
mod pad;
mod state;
mod tray;
mod worker;

use std::process::ExitCode;

use tauri::{Manager as _, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

/// The autostart entry uses this argument. Then the app starts without a window.
const HIDDEN_FLAG: &str = "--hidden";
/// The same argument in the autostart entries of the first builds.
const OLD_HIDDEN_FLAG: &str = "--gizli";

fn main() -> ExitCode {
    let result = tauri::Builder::default()
        // This plugin must be the first. A second start only shows the window.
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
            commands::stop_task,
            commands::pick_path,
            commands::set_autostart,
            commands::set_language,
            commands::open_firmware_folder,
            commands::show_proposals,
            commands::answer_proposal,
        ])
        .setup(|app| {
            let handle = app.handle();
            app.manage(state::AppState::load(handle)?);
            app.manage(worker::Worker::start(handle.clone())?);
            pad::register(handle);
            tray::create(handle)?;
            if std::env::args().any(|arg| arg == HIDDEN_FLAG || arg == OLD_HIDDEN_FLAG)
                && let Some(window) = app.get_webview_window("main")
            {
                window.hide()?;
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // The keys must work when the window is closed. The tray menu has "Quit".
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if let Err(error) = window.hide() {
                    log::warn!("cannot hide the window: {error}");
                }
            }
        })
        .build(tauri::generate_context!());

    match result {
        Ok(app) => {
            app.run(|app, event| {
                // A click on the Dock icon opens a closed window again.
                #[cfg(target_os = "macos")]
                if let tauri::RunEvent::Reopen { .. } = event {
                    tray::show_window(app);
                }
                if let tauri::RunEvent::Exit = event {
                    app.state::<worker::Worker>().close();
                }
            });
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("StackKey cannot start: {error}");
            ExitCode::FAILURE
        }
    }
}
