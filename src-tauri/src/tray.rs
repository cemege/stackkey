use tauri::{
    AppHandle, Emitter as _, Manager as _, Wry,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::{language::Language, state::AppState};

/// Tells the window that it is visible again.
const SHOWN_EVENT: &str = "window-shown";

/// The menu items of the tray icon.
pub struct TrayMenu {
    show: MenuItem<Wry>,
    quit: MenuItem<Wry>,
}

impl TrayMenu {
    /// Shows the menu items in `language`.
    pub fn translate(&self, language: &Language) -> tauri::Result<()> {
        self.show.set_text(language.text("tray.show"))?;
        self.quit.set_text(language.text("tray.quit"))
    }
}

/// Adds the tray icon. With this icon, the user can open the closed window again.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let language = app.state::<AppState>().language();
    let show = MenuItem::with_id(app, "show", language.text("tray.show"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", language.text("tray.quit"), true, None::<&str>)?;
    let mut tray = TrayIconBuilder::new()
        .tooltip("StackKey")
        .menu(&Menu::with_items(app, &[&show, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    app.manage(TrayMenu { show, quit });
    Ok(())
}

/// Shows the window in front of all other windows.
pub fn show_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let shown = window
        .unminimize()
        .and_then(|()| window.show())
        .and_then(|()| window.set_focus());
    if let Err(error) = shown {
        log::warn!("cannot show the window: {error}");
    }
    // The command line for agents starts the app again after each proposal.
    if let Err(error) = app.emit(SHOWN_EVENT, ()) {
        log::warn!("cannot tell the window to read the proposals: {error}");
    }
}
