<p align="center">
  <img src="src-tauri/icons/icon.png" width="112" alt="The StackKey icon">
</p>

<h1 align="center">StackKey</h1>

Give a task to each of the three keys of the Drop + Stack Overflow **The Key** macropad.
StackKey is a desktop app for Windows and macOS. It is written in Rust.

![The macropad floats in space, with light inside its case](docs/screenshot.png)

One key press can do several steps in sequence. A step can press a shortcut, type text,
open an app, a file or a website, start a program with arguments, run a script that you
write, press a media key, or wait.
The macropad on the screen is a 3D model. You can turn it with the mouse, zoom with the
mouse wheel, and pull its cable. If you pull out the plug, the lights go off. Its keys move when
you press the real keys. Its lights show the present colors of the real lights. Without a
macropad, they go through all colors or show one color that you select.

The app is in English and Turkish. Select the language at the top of the window.
You can [add a language](CONTRIBUTING.md#add-a-language) with one file.

## Installing

Download the file for your system from [Releases](../../releases). The installers do not have
a paid certificate. Thus Windows and macOS show a warning the first time.

- **Windows 10 and 11**: run `StackKey_…_x64-setup.exe`. If SmartScreen shows "Windows
  protected your PC", click **More info**. Then click **Run anyway**.
- **macOS 13 and later** (Apple silicon and Intel): open `StackKey_…_universal.dmg` and drag
  StackKey to Applications. macOS blocks the first start. Go to System Settings > Privacy &
  Security and click **Open Anyway**.

## Getting started

1. Install the app as described above.
2. Open the app and click the keyboard status at the top right.
3. Click **Install on the keyboard**. When the app asks, disconnect the cable, hold the Stack
   Overflow key and connect the cable again. The app then installs a small firmware on the
   macropad. On Windows, it asks for a permission first.
4. Click a key, change its task, and save.

The firmware is necessary because the factory firmware sends only Ctrl, C and V. The
computer cannot know if these keys come from the macropad or from your main keyboard.

To set the lights of the macropad to on or off, hold the Stack Overflow key and press C. To
change the light effect, hold the Stack Overflow key and press V. The task of the Stack
Overflow key starts when you release the key.

Click **Light** at the top of the window to select a light effect for the macropad, with its
speed, direction, color and brightness. The window tells what each effect does. The macropad
keeps the lights when you disconnect it.

The macropad also operates without the app, for example on a different computer. The keys
then do play/pause, copy and paste. On a Mac, copy and paste use Cmd, not Ctrl. When the app
starts, the keys start your tasks again. If the app closes unexpectedly, this change takes
approximately 5 seconds.

The app writes the firmware, reads it back and compares it. If this stops before its end, the
macropad is not damaged: do the installation again. In the same window, you can also go back
to Ctrl, C and V. After the first installation, the app needs no manual step for this.

When you close the window, the app continues to run in the tray.

On macOS, shortcuts and typed text need a permission. Give it in System Settings > Privacy &
Security > Accessibility.

## Scripts

With the step "Run a script", a key can do a task that StackKey does not have. Write the
script in the app, click "Save and test", and read its output or error below it.

| Language | System |
| --- | --- |
| PowerShell | Windows |
| Shell (bash) | macOS |
| AppleScript | macOS |
| Python 3 | Windows and macOS, if you install Python |

- The next step starts when the script ends. If the script fails, the task stops.
- A script fails if its exit code is not zero.
- Each script has a time limit of 60 seconds. You can change it, up to 600 seconds.
- Click "Stop" to end a script that runs. This also ends the programs that it started.
  But a program that leaves the process group of the script continues, and so does a script
  if the app crashes.
- The script starts in your home folder.

## Use an AI agent

An AI agent that can use the terminal can use StackKey for you. Click the keyboard status at
the top right and copy the text for the agent. Then tell the agent what a key must do, for
example "the C key must open my project and start the music", or "make the lights red".

The agent uses `stackkey-cli`, a small program that the installer puts next to the app. It
can read the tasks and propose a change. It cannot save a task: StackKey shows you each step,
and the change has an effect only after you approve it.

The agent can do these things without your approval:

- run or stop a task that you saved
- set the lights of the macropad to on or off, and change their effect, color and brightness
- change the settings of the app: language, automatic start, sounds and the lights of the model
- read the status of the keyboard, and open the window for its firmware. Only you can start the
  installation.

You can use the same commands in your own scripts.

[The guide for agents](crates/stackkey-cli/guide.md) shows the commands and the task format.

## Building

You need Rust 1.95 or later, Node 22 or later and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

    npm --prefix ui ci
    ui/node_modules/.bin/tauri build

[CONTRIBUTING.md](CONTRIBUTING.md) tells you how to develop the app.

## Safety

- The app does not connect to the internet.
- The app writes firmware only after you click the button. Many keyboards have the same
  bootloader as The Key. Thus the app writes only if it saw The Key disconnect immediately
  before, or if you confirm the keyboard.
- On Windows, the bootloader needs a driver. The app selects WinUSB, which is a part of
  Windows. It does not install a driver file or a certificate. Only this step uses
  administrator rights.
- The app starts programs without a shell. It opens only `http` and `https` addresses.
- A script can do all that you can do on your computer. Use only a script that you understand.
- The app does not save the output of a script.
- An AI agent can run your saved tasks, but it can only propose a new one. StackKey asks you before it saves the task. This is not
  a protection against a harmful program: a program that runs as your user can also change
  your files directly.
- The app keeps your tasks on your computer as plain text. Do not put passwords in them.

## License

[GPL-3.0-or-later](LICENSE): you can use, change and share StackKey. If you distribute your
version, you must publish its source under the same terms. The [`firmware`](firmware) folder
is based on QMK and has the GPL-2.0-or-later license.
The 3D parts of the switches and keycaps come from two projects with the MIT license.
[`ui/src/assets`](ui/src/assets/README.md) gives credit to them.

This is not an official project. Stack Overflow and Drop do not support or approve it.
Their names and logos belong to them, and are here only to show the product. The license
does not include them.
