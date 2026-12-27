# Keyboard firmware

**License: GPL-2.0-or-later** (see `LICENSE` in this folder), while the rest of the
repository is GPL-3.0-or-later. These files are built from [QMK](https://github.com/qmk/qmk_firmware),
run on the keyboard itself, and only talk to the app through ordinary key presses.

`keymap.c` makes the keys send F16, F17 and F18 from left to right and keeps the
slow colour cycle of the original lights.

| File in `prebuilt/` | Use |
| --- | --- |
| `thekey_v2_stackkey.hex` | StackKey layout, V2 (acrylic case) |
| `thekey_v1_stackkey.hex` | StackKey layout, V1 (metal case) |
| `thekey_v?_fabrika.hex` | Back to plain Ctrl, C and V |

The `fabrika` files are QMK's official default layout for these keyboards. They
restore the original keys, but are not a copy of the firmware they shipped with.

Only the V2 case has been modelled and measured. The V1 build is untested.

## Building

The prebuilt files come from QMK commit `6edd6171afbf32db7149817868f47aadf6259ebe`.
Copy `keymap.c` to `keyboards/drop/thekey/keymaps/stackkey/` in that checkout, then:

    make drop/thekey/v2:stackkey   # or v1
    make drop/thekey/v2:default    # the "fabrika" file

## LUFA

QMK talks USB through [LUFA](https://github.com/qmk/lufa), so the prebuilt files contain it:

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
