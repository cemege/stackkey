# StackKey: instructions for AI agents

StackKey gives a task to each of the three keys of a small keyboard. The keys are
`logo` (left), `c` (middle) and `v` (right). A task has a name and a list of steps.
When the user presses the key, StackKey does the steps in sequence.

| You want to | Command | Approval of the user |
| --- | --- | --- |
| Read the tasks | `stackkey-cli show` | no |
| Change a task | `stackkey-cli propose` | yes, in the StackKey window |
| Run or stop a saved task | `stackkey-cli run`, `stackkey-cli stop` | no |
| Control the lights of the keyboard | `stackkey-cli lights` | no |
| Read or change the settings of the app | `stackkey-cli settings` | no |
| Read the status of the keyboard, or open its setup | `stackkey-cli keyboard` | no |

You cannot save a task yourself. `stackkey-cli COMMAND --help` shows the options of a command.
Exit code 0 is a success and exit code 1 is an error. The error output gives the cause. Exit
code 2 is an incorrect command line.

## Change a task

1. Read the current task: `stackkey-cli show c`.
2. Write the new task to a JSON file. The new task replaces the full task of the key.
   Keep the steps that the user did not ask you to change.
3. Tell the user what the task does. Tell them to look at the StackKey window.
4. Propose the task: `stackkey-cli propose c --file task.json`.
5. Read the status in the output and tell the user the result.

`propose` opens the StackKey window and waits 60 seconds for the answer. Use
`--wait SECONDS` for a different time. Use `--file -` to read the task from the
standard input.

| Status | Exit code | Meaning |
| --- | --- | --- |
| `approved` | 0 | StackKey saved the task. |
| `rejected` | 3 | The user did not accept the task. Ask why. Do not propose it again without a change. |
| `pending` | 4 | There is no answer yet. Use `stackkey-cli status ID` later. |
| `unknown` | 5 | The id is not known, or a newer proposal for the same key replaced it. |

## Run a task

`stackkey-cli run c` does the same as a press of the C key: it runs the saved task. Run a task
only if the user asked for it. A step such as `typeText` or `shortcut` uses the window that is
active, and this can be the terminal where you work.

| Status | Exit code | Meaning |
| --- | --- | --- |
| `done` | 0 | The task ended. |
| `failed` | 6 | A step failed, or the task did not start. `message` gives the cause. |
| `running` | 4 | The task continues after the maximum time. Use `--wait SECONDS` for a longer time. |

`stackkey-cli stop` stops the task that runs now and removes the tasks that wait.

## Lights

These commands control the lights of the keyboard immediately. The StackKey app does not
have to run.

| Command | Function |
| --- | --- |
| `stackkey-cli lights show` | Reads the lights. |
| `stackkey-cli lights effects` | Prints all effects and their options as JSON. |
| `stackkey-cli lights off` | Sets the lights to off. |
| `stackkey-cli lights on` | Sets the lights to on, with the last effect. |
| `stackkey-cli lights on --color ff0000` | Shows one color. |
| `stackkey-cli lights on --effect breathing --color 00ff00` | Shows an effect with a color. |
| `stackkey-cli lights on --effect snake --speed 3 --direction reverse` | Shows an effect with options. |
| `stackkey-cli lights on --speed 2` | Changes only the speed of the current effect. |
| `stackkey-cli lights on --brightness 40` | Changes only the brightness, in percent. |

Each command prints the lights after the change, for example:

    { "power": "on", "effect": "solid", "color": "ff0000", "brightness": 100 }

Write the color as six hexadecimal digits, without `#`. The color sets only the hue and the
saturation. Use `--brightness` for a darker light. A color without an effect and its options
selects `solid`. The output can show a color that is slightly different.

| Effect | Lights | Options |
| --- | --- | --- |
| `solid` | One color that does not move | color, brightness |
| `breathing` | One color that slowly gets brighter and darker | speed 1 to 4, color |
| `rainbow-mood` | One color, which goes through all colors | speed 1 to 3, brightness |
| `rainbow-swirl` | Different colors that move around the keyboard | speed 1 to 3, direction, brightness |
| `snake` | A line of light that moves in one direction | speed 1 to 3, direction, color, brightness |
| `knight` | A line of light that moves to one side and back | speed 1 to 3, color, brightness |
| `christmas` | Red and green | none |
| `gradient` | Adjacent colors that do not move | range 1 to 5, direction, color, brightness |
| `rgb-test` | Red, green and blue, one after the other | brightness |
| `alternating` | The two halves go on and off | color, brightness |
| `twinkle` | Lights that go on and off at random | speed 1 to 3, random colors, color, brightness |

| Option | Values | Without this option, a new effect uses |
| --- | --- | --- |
| `--speed` | 1 is the slowest | 1 |
| `--direction` | `forward` or `reverse` | `forward` |
| `--range` | From 1 (some similar colors) to 5 (all colors) | 5 |
| `--random-colors` | `on` or `off`. With `on`, the effect does not use `--color` | `off` |

If you do not give `--effect`, the options change the current effect and its other options stay.

- The keyboard keeps the lights when the user disconnects it. If you change the lights for a
  short time, read them first and set them back.
- Do not change the lights again and again in a loop. Each change writes to the memory of the
  keyboard, and this memory wears out. Use an effect that moves.
- If the output tells that the firmware is missing or too old, tell the user. They install
  the firmware in the StackKey window.

## Settings

`stackkey-cli settings show` prints the settings. `stackkey-cli settings set` changes one or
more of them, for example `stackkey-cli settings set --language tr --sound off`.

| Option | Value |
| --- | --- |
| `--language` | The language tag, such as `en` or `tr` |
| `--autostart` | `on` or `off`: StackKey starts together with the computer |
| `--sound` | `on` or `off`: the model on the screen makes sounds when the user clicks it. The keys of the real keyboard make no sound in the app |
| `--model-light` | The lights of the model on the screen if there is no keyboard: `cycle`, `white`, or a hue from 0 (red) to 359 |

`--model-light` does not change the lights of the keyboard. Use `lights` for them. If a
keyboard is connected, the model shows its lights.

## Keyboard

`stackkey-cli keyboard show` prints the status:

- `connected`: the keyboard is connected.
- `model`: `v1` or `v2`. It is `null` if the keyboard does not tell its model.
- `layout`: `stackkey` if the StackKey firmware is installed. With `factory`, the keys cannot
  start tasks.
- `outdated`: StackKey has a newer firmware.

You cannot install the firmware, because the user must confirm it and possibly disconnect the
cable. `stackkey-cli keyboard setup` opens the window for this. Tell the user to click the
button in it.

`run`, `stop`, `settings` and `keyboard setup` need the StackKey app. They start it if it does
not run.

## Rules

- Do not change the settings file of StackKey. The app does not see the change and can
  write over it.
- Do not put a password, a token or other secret data in a task. StackKey keeps the tasks
  as plain text.
- Use only programs and files that are on the computer of the user. Find the absolute path
  first.

## Task format

```json
{
  "name": "Start work",
  "steps": [
    { "type": "openUrl", "url": "https://github.com" },
    { "type": "wait", "ms": 500 },
    { "type": "shortcut", "chord": { "modifiers": ["primary"], "key": "L" } },
    { "type": "typeText", "text": "Hello" },
    { "type": "media", "key": "playPause" }
  ]
}
```

The name has a maximum of 40 characters. A task has a maximum of 20 steps. StackKey does
not accept unknown fields.

| Step | Fields |
| --- | --- |
| `shortcut` | `chord.modifiers`: a list of `primary`, `control`, `alt`, `shift`, `meta`. `primary` is Ctrl on Windows and Command on macOS. `chord.key`: `A` to `Z`, `0` to `9`, `F1` to `F12`, `Enter`, `Tab`, `Space`, `Escape`, `Backspace`, `Delete`, `ArrowUp`, `ArrowDown`, `ArrowLeft`, `ArrowRight`, `Home`, `End`, `PageUp` or `PageDown`. |
| `typeText` | `text`: a maximum of 5000 characters. StackKey types it in the active window. |
| `openUrl` | `url`: an `http` or `https` address. |
| `openPath` | `path`: the absolute path of an app, a file or a folder. The effect is the same as a double click. |
| `runProgram` | `program`: the absolute path of a program. `args`: a list with a maximum of 32 arguments. There is no shell, so `~`, `*`, `$HOME` and pipes do not work. |
| `runScript` | `language`: `powershell` (Windows), `shell` (bash, macOS), `applescript` (macOS) or `python` (Python 3, if the user installed it). `source`: the full text of the script, a maximum of 20000 characters. `timeoutSeconds`: 1 to 600. The default is 60. |
| `media` | `key`: `playPause`, `next`, `previous`, `mute`, `volumeUp` or `volumeDown`. |
| `wait` | `ms`: a maximum of 60000. |

StackKey does not wait for the end of a program before the next step. Add a `wait` step if
the next step needs the window of the program.

## Scripts

Use `runScript` when the other steps cannot do the work. Put the full source in the task,
not the path of a script file. Then the user can read what they approve.

- The next step starts when the script ends.
- A script fails if its exit code is not zero. Then the task stops.
- StackKey stops a script that is longer than its time limit.
- The script starts in the home folder of the user.
- You do not get the output of the script, because it can contain private data. After the
  approval, you can run the task to see if it fails. If you need the output, ask the user to
  click "Test" in StackKey and to copy it.

```json
{
  "name": "Count downloads",
  "steps": [
    {
      "type": "runScript",
      "language": "python",
      "source": "from pathlib import Path\nprint(len(list((Path.home() / 'Downloads').iterdir())))",
      "timeoutSeconds": 10
    }
  ]
}
```

## Programs

A program on Windows:

```json
{
  "name": "Open project",
  "steps": [
    { "type": "runProgram", "program": "C:\\Windows\\explorer.exe", "args": ["C:\\Projects"] }
  ]
}
```

A program on macOS:

```json
{
  "name": "Open project",
  "steps": [
    { "type": "runProgram", "program": "/usr/bin/open", "args": ["-a", "Terminal", "/Applications"] }
  ]
}
```
