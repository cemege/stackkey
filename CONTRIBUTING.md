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

## Language

Write everything in this repository in English. This includes code, comments, file names,
documents, commit messages and pull requests. Other languages are only for the translations
of the app.

Obey ASD-STE100 (Simplified Technical English):

- Use short sentences: 20 words or fewer for an instruction, 25 for a description.
- Give one instruction in one sentence.
- Use the active voice and simple words.
- Use one word for one meaning.
- Do not use contractions or idioms.

## Branches and pull requests

- Change `main` only through a pull request. This rule also applies to the maintainer.
- Start a branch from `main`. Give it a short name, such as `fix/tray-icon` or `docs/setup`.
- Make one change in one pull request.
- Make sure that CI passes on Windows and macOS. GitHub blocks the merge until it does.
- Do not commit secrets or personal data. The `secret scan` check examines each pull request.
  To run the scan on your computer, install [gitleaks](https://github.com/gitleaks/gitleaks)
  and run `gitleaks git --redact --verbose`.
- Add tests for new behavior. For a fix, add a test that fails without the fix.
- Write the title as an instruction, such as "Keep the window position after a restart".
  GitHub squashes each pull request into one commit. The title becomes the commit message and
  a line in the release notes.
- GitHub deletes the branch after the merge.

## Versions

StackKey uses [semantic versioning](https://semver.org). A tag looks like `v0.2.0`.
The root `Cargo.toml` contains the version. Change the version in a separate pull request
immediately before a release.

| Part | Increase it for |
| --- | --- |
| Patch: `0.1.0` to `0.1.1` | Fixes only |
| Minor: `0.1.1` to `0.2.0` | New features. Before 1.0, also changes that break compatibility |
| Major: `1.4.0` to `2.0.0` | Changes that break compatibility with saved settings or firmware |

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
