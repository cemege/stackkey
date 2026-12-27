# Contributing

Issues, pull requests and forks are all welcome. For a larger change, please open an
issue first so we can agree on the direction.

## Setup

Install the tools listed in the [README](README.md#building), then:

    npm --prefix ui ci
    ui/node_modules/.bin/tauri dev

No macropad at hand? `npm --prefix ui run dev` opens the interface in a browser with
sample data. To test the whole app, send F16, F17 or F18 from any key remapper.

## Where things are

| Folder | What it holds |
| --- | --- |
| `crates/stackkey-core` | Tasks, validation, storage. No OS calls, so it is easy to test. |
| `src-tauri` | Window, tray, global shortcuts, synthetic key presses |
| `ui` | 3D scene and editor |
| `firmware` | QMK keymap |

A new kind of step touches `task.rs` and `runner.rs` in the core, `executor.rs` in the
app, and `types.ts`, `steps.ts` and `editor.ts` in the interface.

## Before you open a pull request

    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    npm --prefix ui run check && npm --prefix ui test

If you changed the Rust dependencies, also update the licence list that ships with the
app (`cargo install cargo-about --locked --features cli` once):

    cargo about generate --frozen --fail about.hbs -o src-tauri/licenses/rust-packages.txt

CI runs the same checks on Windows and macOS. The Rust conventions are in
[docs/rust-guidelines.md](docs/rust-guidelines.md).

## Releasing

1. Raise `version` in the root `Cargo.toml`, run `cargo check` to update `Cargo.lock`, and
   merge that to `main`.
2. Push a matching tag, such as `v0.2.0`. CI builds both installers and puts them on a draft
   release.
3. Try the installers, then publish the draft on GitHub.

## Licensing

Contributions are licensed like the folder they are in: GPL-2.0-or-later for
`firmware`, GPL-3.0-or-later for everything else. You are free to fork; if you distribute
your version, keep the license files and publish its source under the same terms.
