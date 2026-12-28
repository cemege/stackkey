# Keyboard firmware

**License: GPL-2.0-or-later** (refer to `LICENSE` in this directory). The other parts of
the repository have the license GPL-3.0-or-later. These files come from
[QMK](https://github.com/qmk/qmk_firmware) and operate on the keyboard.

The lights slowly go through all colors, the same as with the factory firmware. The keys
have these functions:

| Keys | While the app runs | Without the app |
| --- | --- | --- |
| Stack Overflow | F16 | Play/pause |
| C | F17 | Copy |
| V | F18 | Paste |
| Hold Stack Overflow, press C | Sets the lights to on or off | The same |
| Hold Stack Overflow, press V | Changes the light effect | The same |

Copy and paste use Cmd on a Mac and Ctrl on other computers. QMK finds the operating system
from the USB messages at the start. If it is not sure, the keyboard uses Ctrl.

The keyboard keeps these settings when you disconnect the cable. Because the Stack Overflow
key can start such a combination, the keyboard sends its code when you release the key.

`rules.mk` adds a second USB interface ("raw HID"). The app uses it for
five commands. The keyboard sends data through this interface only as the answer to commands 4 and 5.

| Command | Function |
| --- | --- |
| 1 | Starts the bootloader. Thus a subsequent installation needs no manual step |
| 2 | The app runs. The app sends this each second |
| 3 | The app closes |
| 4 | Reads or changes the lights. The keyboard answers with the lights after the change |
| 5 | Reads the color of each LED at this moment. The model on the screen shows them |

The data of command 4 comes after the text "StackKey" and a zero:

| Byte | Value |
| --- | --- |
| 0 | What to change: 1 = on or off, 2 = effect, 4 = color, 8 = brightness, or the sum. 0 only reads |
| 1 | 1 = on, 0 = off |
| 2 | The number of the effect in the list `EFFECTS` in `keymap.c` |
| 3, 4 | Hue and saturation |
| 5 | Brightness |
| 6 | The variant of the effect, from 0. It selects one of the QMK modes of the effect, for example a speed. It changes together with the effect |

The answer to command 5 has the number of LEDs in byte 0. Red, green and blue of each LED
follow, in the sequence of the light effects.

If the keyboard gets no command 2 for 5 seconds, it continues without the app.

| File in `prebuilt/` | Function |
| --- | --- |
| `thekey_v2_stackkey.hex` | StackKey layout for V2 (acrylic case) |
| `thekey_v1_stackkey.hex` | StackKey layout for V1 (metal case) |
| `thekey_v?_factory.hex` | Factory layout: Ctrl, C and V |

The `factory` files contain the default QMK layout for these keyboards. The keys then
send Ctrl, C and V again. But these files are not a copy of the initial firmware.

The first version of the V2 file operates on a real keyboard. There was no test of the other
files on a real keyboard.

If you change the firmware, increase the version in `config.h`. The app then offers an update.

## How to build the files

The files in `prebuilt/` come from QMK commit `6edd6171afbf32db7149817868f47aadf6259ebe`.

1. Get this version of QMK.
2. Copy `keymap.c`, `config.h` and `rules.mk` to `keyboards/drop/thekey/keymaps/stackkey/`.
3. Run these commands:

        make drop/thekey/v2:stackkey   # or v1
        make drop/thekey/v2:default    # the "factory" file

## How to test the keymap

The test in `test/` operates on a computer, without QMK. Its first lines show the command.

## LUFA

QMK uses [LUFA](https://github.com/qmk/lufa) for USB. Thus the prebuilt files contain LUFA:

    Copyright (C) Dean Camera, 2021.

    Permission to use, copy, modify, and distribute this software
    and its documentation for any purpose is hereby granted without
    fee, provided that the above copyright notice appear in all
    copies and that both that the copyright notice and this
    permission notice and warranty disclaimer appear in supporting
    documentation, and that the name of the author not be used in
    advertising or publicity pertaining to distribution of the
    software without specific, written prior permission.

    The author disclaims all warranties with regard to this
    software, including all implied warranties of merchantability
    and fitness.  In no event shall the author be liable for any
    special, indirect or consequential damages or any damages
    whatsoever resulting from loss of use, data or profits, whether
    in an action of contract, negligence or other tortious action,
    arising out of or in connection with the use or performance of
    this software.
