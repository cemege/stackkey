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
