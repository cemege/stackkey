# Contributing

Issues, pull requests and forks are welcome. Before you start a large change, open an issue.
Then we can agree on the design.

## Setup

Install the tools from the [README](README.md#building). Then:

    npm --prefix ui ci
    ui/node_modules/.bin/tauri dev

You can work without a macropad. `npm --prefix ui run dev` shows the interface in a browser
with sample data. To test the full app, send F16, F17 or F18 from a key remapper.

## Where things are

| Folder | What it holds |
| --- | --- |
| `crates/stackkey-core` | Tasks, validation, storage. It does not call the operating system, thus it is easy to test. |
| `crates/stackkey-cli` | Command line for AI agents. It proposes tasks and the user approves them in the app. It also runs saved tasks and changes the lights and the settings. |
| `crates/stackkey-device` | Finds the macropad and sends commands to its firmware |
| `crates/stackkey-flash` | Writes firmware through the USB bootloader. Its tests simulate the bootloader. |
| `crates/stackkey-driver` | Selects the WinUSB driver on Windows. One test needs administrator rights, thus only CI runs it. |
| `crates/stackkey-script` | Runs scripts and collects their output. Its tests run real scripts. |
| `src-tauri` | Window, tray, global shortcuts, synthetic key presses |
| `ui` | 3D scene and editor |
| `firmware` | QMK keymap |
| `locales` | All text that the user sees, one file for each language |

To add a new type of step, change these files:

- `task.rs` and `runner.rs` in the core
- `executor.rs` in the app
- `types.ts`, `steps.ts`, `editor.ts` and `approval.ts` in the interface
- `guide.md` in `crates/stackkey-cli`, which tells AI agents the task format
- each file in `locales`

## Add a language

1. Copy `locales/en.json` to `locales/<tag>.json`. Use a language tag, such as `de` or `pt-BR`.
2. Translate the values. Do not change the keys, or the names in braces such as `{name}`.
3. Set `language.name` to the name of the language in that language, such as `Deutsch`.
4. Run the tests. They find missing keys, unknown keys and incorrect names in braces.

You do not change code. The build finds the file, and the app shows the language in its list.
English is the default language.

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

If you changed the Rust dependencies, also update the license list. The installers contain it.
Install the tool one time with `cargo install cargo-about --locked --features cli`. Then:

    cargo about generate --frozen --fail about.hbs -o src-tauri/licenses/rust-packages.txt

CI runs the same checks on Windows and macOS. The Rust rules are in
[docs/rust-guidelines.md](docs/rust-guidelines.md).

## Releasing

1. Change `version` in the root `Cargo.toml`. Run `cargo check` to update `Cargo.lock`.
   Merge the two files into `main`.
2. Push a tag with the same version, such as `v0.2.0`. CI builds the two installers and puts
   them on a draft release.
3. Test the installers. Then publish the draft on GitHub.

## Licensing

Your contribution gets the license of its folder: GPL-2.0-or-later for `firmware`,
GPL-3.0-or-later for all other folders. You can fork the project. If you distribute your
version, keep the license files and publish its source under the same terms.
