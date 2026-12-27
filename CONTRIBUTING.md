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

## Branches and pull requests

- `main` changes only through pull requests, for the maintainer too. Force pushes to it are off.
- Start a branch from `main` with a short name, such as `fix/tray-icon` or `docs/setup`.
- Keep a pull request to one change. CI has to pass on Windows and macOS before it can be
  merged.
- Pull requests are squash merged: each becomes one commit on `main`, and its title becomes
  the commit message and a line in the release notes. Write the title as an instruction
  that says what changes, such as "Keep the window position after a restart".
- The branch is deleted after the merge.

## Versions

StackKey follows [semantic versioning](https://semver.org), with tags such as `v0.2.0`.
The version lives in the root `Cargo.toml` and changes in its own pull request, right
before a release, not in feature pull requests.

| Part | Raise it for |
| --- | --- |
| Patch: `0.1.0` to `0.1.1` | Fixes only |
| Minor: `0.1.1` to `0.2.0` | New features. Before 1.0, also breaking changes |
| Major: `1.4.0` to `2.0.0` | Breaking changes, such as saved settings or firmware that stop working |

## Before you open a pull request

    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    npm --prefix ui run check && npm --prefix ui test

CI runs the same checks on Windows and macOS. The Rust conventions are in
[docs/rust-guidelines.md](docs/rust-guidelines.md).

## Licensing

Contributions are licensed like the folder they are in: GPL-2.0-or-later for
`firmware`, GPL-3.0-or-later for everything else. You are free to fork; if you distribute
your version, keep the license files and publish its source under the same terms.
