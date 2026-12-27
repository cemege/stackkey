# StackKey

Give the three keys of the Drop + Stack Overflow **The Key** macropad a job.
A desktop app for Windows and macOS, written in Rust. [Türkçe](README.tr.md)

![The macropad floating in space, lit from inside](docs/screenshot.png)

One press can run several steps in order: press a shortcut, type text, open an app,
file or website, start a program with arguments, press a media key, or wait.
The pad on screen is a 3D model you can spin with the mouse, and its keys move with
the real ones.

The interface is in Turkish for now. Translations are welcome.

## Getting started

1. Build the app as described below.
2. Open it and click the keyboard status at the top right. The steps there put a small
   firmware on the pad, once. Out of the box the pad sends plain Ctrl, C and V, which
   the computer cannot tell apart from your main keyboard.
3. Click a key, edit its task, save.

Closing the window leaves the app running in the tray.

On macOS, shortcuts and typed text need permission under System Settings > Privacy &
Security > Accessibility.

## Building

You need Rust 1.95 or later, Node 22 or later and
[Tauri's prerequisites](https://v2.tauri.app/start/prerequisites/).

    npm --prefix ui ci
    ui/node_modules/.bin/tauri build

See [CONTRIBUTING.md](CONTRIBUTING.md) for development.

## Safety

- The app never connects to the internet.
- Programs are started without a shell, and only `http(s)` addresses are opened.
- Tasks are stored on your computer as plain text, so do not put passwords in them.

## License

[GPL-3.0-or-later](LICENSE): you may use, change and share StackKey, and versions you
distribute have to stay open source under the same terms. The [`firmware`](firmware)
folder is based on QMK and licensed under GPL-2.0-or-later.
The switch and keycap meshes come from two MIT-licensed projects, credited in
[`ui/src/assets`](ui/src/assets/README.md).

This is an unofficial project. It is not affiliated with or endorsed by Stack Overflow
or Drop. Their names and logos belong to them and appear only to depict the product;
the license does not cover them.
