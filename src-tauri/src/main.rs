//! Desktop app that gives a task to each key of The Key.

// Without this line, Windows opens a console window together with the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod executor;
mod firmware;
mod flasher;
mod language;
mod link;
mod pad;
mod remote;
mod settings;
mod state;
mod tray;
mod worker;

use std::{process::ExitCode, sync::Mutex};

use stackkey_core::Mailbox;
use stackkey_device::ColorReader;
use tauri::{Manager as _, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

/// The autostart entry uses this argument. Then the app starts without a window.
const HIDDEN_FLAG: &str = "--hidden";
/// The same argument in the autostart entries of the first builds.
const OLD_HIDDEN_FLAG: &str = "--gizli";
/// With this argument, the app only selects the driver for the bootloader. It
/// starts itself in this way to get administrator rights for only this step.
#[cfg(windows)]
const DRIVER_FLAG: &str = "--install-keyboard-driver";

fn main() -> ExitCode {
    #[cfg(windows)]
    if std::env::args().nth(1).as_deref() == Some(DRIVER_FLAG) {
        let code = stackkey_driver::install().map_or_else(|error| error.code(), |()| 0);
        std::process::exit(code);
    }
    let result = tauri::Builder::default()
        // This plugin must be the first. A second start only shows the window.
        .plugin(tauri_plugin_single_instance::init(|app, arguments, _| {
            // The command line starts the app hidden if it gets no answer.
            if !arguments.iter().any(|argument| argument == HIDDEN_FLAG) {
                tray::show_window(app);
            }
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
            commands::change_settings,
            commands::request_lights,
            commands::read_light_colors,
            commands::take_setup_request,
            commands::open_firmware_folder,
            commands::start_flash,
            commands::cancel_flash,
            commands::show_proposals,
            commands::answer_proposal,
        ])
        .setup(|app| {
            let handle = app.handle();
            app.manage(state::AppState::load(handle)?);
            app.manage(flasher::Flasher::default());
            app.manage(Mutex::new(ColorReader::default()));
            app.manage(worker::Worker::start(handle.clone())?);
            pad::register(handle);
            app.manage(link::Link::start()?);
            tray::create(handle)?;
            // The requests use all parts above.
            remote::start(handle.clone(), Mailbox::new(&app.path().app_config_dir()?))?;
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
                // Without its firmware, the keyboard does not operate. Thus the flash
                // must end before the app does.
                if let tauri::RunEvent::ExitRequested { api, .. } = &event
                    && app.state::<flasher::Flasher>().is_writing()
                {
                    api.prevent_exit();
                    tray::show_window(app);
                }
                if let tauri::RunEvent::Exit = event {
                    app.state::<link::Link>().close();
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
