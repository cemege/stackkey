# StackKey

Desktop app that gives the three keys of the Drop + Stack Overflow "The Key"
macropad a task. Rust (Tauri 2) and TypeScript (three.js), for Windows and macOS.

## Layout

- `crates/stackkey-core`: task model, validation, storage, order of execution. Never touches the OS.
- `src-tauri`: window, tray, global shortcuts, synthetic input, USB device list.
- `ui`: 3D scene and task editor.
- `firmware`: QMK keymap and prebuilt files. Built from QMK, GPL-2.0-or-later.

Path of a key press: the pad sends F16/F17/F18 (`firmware/keymap.c`) → `pad.rs` →
queue in `worker.rs` → `run_task` → `executor.rs`.
The codes in `keymap.c` and `pad.rs` have to match.

## Rules

Read `docs/rust-guidelines.md` before writing Rust. After a change:

    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    npm --prefix ui run check && npm --prefix ui test

- Text the user sees is Turkish; code, comments and docs are English.
- A new permission for the window goes into both `build.rs` and `capabilities/main.json`.
- The window can start a saved task but never hand over steps to run.
- Do not push to `main`. Work on a branch and open a pull request. Its title becomes the commit.
- Write all English text in ASD-STE100. `CONTRIBUTING.md` has the language, pull request and
  version rules.
