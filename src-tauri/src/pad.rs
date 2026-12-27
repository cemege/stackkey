use serde::Serialize;
use stackkey_core::PadKey;
use tauri::{AppHandle, Emitter as _, Manager as _, Wry, plugin::TauriPlugin};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt as _, Shortcut, ShortcutState};

use crate::{state::AppState, worker::Worker};

/// The window gets this event when a key of the pad moves.
const KEY_EVENT: &str = "pad-key";

#[derive(Debug, Clone, Serialize)]
struct KeyEvent {
    key: PadKey,
    down: bool,
}

/// The key code that the firmware sends for each key. `firmware/keymap.c` must
/// have the same codes.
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

/// Gets the keys of the pad, also when a different window is active.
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
                log::warn!("cannot send the key event to the window: {error}");
            }
            if down {
                app.state::<Worker>().request(key);
            }
        })
        .build()
}

/// Registers the three keys. If a different app uses a key, the window shows a
/// message and the other keys work.
pub fn register(app: &AppHandle) {
    for key in PadKey::ALL {
        if let Err(error) = app.global_shortcut().register(shortcut(key)) {
            let state = app.state::<AppState>();
            state.add_notice(state.language().fill(
                "notice.keyInUse",
                &[
                    ("key", &code(key).to_string()),
                    ("error", &error.to_string()),
                ],
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_firmware_sends_the_keys_that_the_app_registers() {
        let keymap = include_str!("../../firmware/keymap.c");
        let layout = PadKey::ALL
            .map(|key| format!("KC_{}", code(key)))
            .join(", ");
        assert!(keymap.contains(&format!("LAYOUT({layout})")));
    }
}
