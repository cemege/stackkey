# StackKey

Desktop app that gives a task to each of the three keys of the Drop + Stack Overflow
"The Key" macropad. Rust (Tauri 2) and TypeScript (three.js), for Windows and macOS.

## Layout

- `crates/stackkey-core`: task model, validation, storage, order of execution. It does not call the operating system.
- `crates/stackkey-cli`: command line for AI agents. `src-tauri/src/bin` starts it, so that Tauri packs it.
- `crates/stackkey-device`: finds the pad in the USB devices and sends commands to its firmware. The app and the CLI use it.
- `crates/stackkey-flash`: bootloader protocol and Intel HEX files. Its tests simulate the bootloader.
- `crates/stackkey-driver`: selects the WinUSB driver of Windows. The only crate with `unsafe`.
- `crates/stackkey-script`: runs the script of a step: interpreter, time limit, stop, output.
- `src-tauri`: window, tray, global shortcuts, synthetic input, flash.
- `ui`: 3D scene and task editor.
- `locales`: all text that the user sees, one JSON file for each language.
- `firmware`: QMK keymap and prebuilt files. Built from QMK, GPL-2.0-or-later.

Path of a key press: the pad sends F16/F17/F18 (`firmware/keymap.c`) → `pad.rs` →
queue in `worker.rs` → `run_task` → `executor.rs`.
The codes in `keymap.c` and `pad.rs` must be the same.

The pad sends these codes only while `link.rs` tells it each second that the app runs. Without
this, it does play/pause, copy and paste. The commands in `keymap.c` and
`stackkey-device` must be the same.

Path of a light command: `stackkey-cli lights`, or `lightsPanel.ts` → `commands.rs` →
`stackkey-device/src/lights.rs` → `keymap.c`, which answers with the lights. The command line does
not need the app. `effect.rs` has the options of each effect, and `ui/src/effects.json` must
have the same list.

Path of the light colors to the model: `liveLights.ts` → `commands.rs` →
`stackkey-device/src/colors.rs` → `keymap.c`, which answers with the color of each LED.

Path of `stackkey-cli run`, `stop`, `settings` and `keyboard setup`: `ask.rs` → a file in
`mailbox.rs` → `remote.rs` in the app → an answer file.

Path of a flash: `flash.ts` → `flasher.rs` (finds the pad, driver, progress) → `stackkey-flash`.
If you change `keymap.c`,
`config.h` or `rules.mk`, increase the version in `config.h` and `stackkey-device`, run the test in
`firmware/test`, and build the files in `firmware/prebuilt` again.

## Rules

Read `docs/rust-guidelines.md` before you write Rust. After a change:

    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    npm --prefix ui run check && npm --prefix ui test

- Do not write text for the user in code. Add a key to each file in `locales`, and get it with
  `t()` in TypeScript or `language.rs` in Rust. English is the default language.
- Add a new permission for the window to `build.rs` and to `capabilities/main.json`.
- People and AI agents both use StackKey. If you add a function to the window, also add it to
  `stackkey-cli` and its guide where this is possible and safe.
- `stackkey-cli` can propose a task (`proposal.rs`), but it must not save one. It can run only a
  saved task. It must not start a flash, and it must not get the output of a script.
- If you change a step, also change `crates/stackkey-cli/guide.md` and `details()` in `ui/src/approval.ts`.
- The window can start a saved task. It must not send steps to run.
- Do not write the source or the output of a script to a log. They can contain private data.
- Do not push to `main`. Work on a branch and open a pull request. Its title becomes the commit.
- Write all English text in ASD-STE100. `CONTRIBUTING.md` has the language, pull request and
  version rules.
