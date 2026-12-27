# StackKey

Desktop app that gives a task to each of the three keys of the Drop + Stack Overflow
"The Key" macropad. Rust (Tauri 2) and TypeScript (three.js), for Windows and macOS.

## Layout

- `crates/stackkey-core`: task model, validation, storage, order of execution. It does not call the operating system.
- `crates/stackkey-script`: runs the script of a step: interpreter, time limit, stop, output.
- `src-tauri`: window, tray, global shortcuts, synthetic input, USB device list.
- `ui`: 3D scene and task editor.
- `locales`: all text that the user sees, one JSON file for each language.
- `firmware`: QMK keymap and prebuilt files. Built from QMK, GPL-2.0-or-later.

Path of a key press: the pad sends F16/F17/F18 (`firmware/keymap.c`) → `pad.rs` →
queue in `worker.rs` → `run_task` → `executor.rs`.
The codes in `keymap.c` and `pad.rs` must be the same.

## Rules

Read `docs/rust-guidelines.md` before you write Rust. After a change:

    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    npm --prefix ui run check && npm --prefix ui test

- Do not write text for the user in code. Add a key to each file in `locales`, and get it with
  `t()` in TypeScript or `language.rs` in Rust. English is the default language.
- Add a new permission for the window to `build.rs` and to `capabilities/main.json`.
- The window can start a saved task. It must not send steps to run.
- Do not write the source or the output of a script to a log. They can contain private data.
- Do not push to `main`. Work on a branch and open a pull request. Its title becomes the commit.
- Write all English text in ASD-STE100. `CONTRIBUTING.md` has the language, pull request and
  version rules.
