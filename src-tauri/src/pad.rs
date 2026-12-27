use serde::Serialize;
use stackkey_core::PadKey;
use tauri::{AppHandle, Emitter as _, Manager as _, Wry, plugin::TauriPlugin};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt as _, Shortcut, ShortcutState};

use crate::{state::AppState, worker::Worker};

/// Event sent to the window when a key of the pad moves.
const KEY_EVENT: &str = "pad-key";

#[derive(Debug, Clone, Serialize)]
struct KeyEvent {
    key: PadKey,
    down: bool,
}

/// The key code our firmware sends for each key. `firmware/keymap.c` must match.
const fn code(key: PadKey) -> Code {
    match key {
        PadKey::Logo => Code::F16,
        PadKey::C => Code::F17,
        PadKey::V => Code::F18,
    }
}

fn shortcut(key: PadKey) -> Shortcut {
    Shortcut::new(None, code(key))
}

/// Listens for the pad's keys, whichever window is focused.
pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, pressed, event| {
            let Some(key) = PadKey::ALL
                .into_iter()
                .find(|key| shortcut(*key) == *pressed)
            else {
                return;
            };
            let down = event.state() == ShortcutState::Pressed;
            if let Err(error) = app.emit(KEY_EVENT, KeyEvent { key, down }) {
                log::warn!("could not tell the window about a key: {error}");
            }
            if down {
                app.state::<Worker>().request(key);
            }
        })
        .build()
}

/// Claims the three keys. A key that another app holds becomes a notice rather
/// than a crash, so the other two still work.
pub fn register(app: &AppHandle) {
    for key in PadKey::ALL {
        if let Err(error) = app.global_shortcut().register(shortcut(key)) {
            app.state::<AppState>().add_notice(format!(
                "{} dinlenemiyor, başka bir uygulama kullanıyor olabilir: {error}",
                code(key)
            ));
        }
    }
}
