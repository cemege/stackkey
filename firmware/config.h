// SPDX-License-Identifier: GPL-2.0-or-later
#pragma once

// The app reads this number from the USB version of the keyboard and offers an update if
// it is too low. Increase it for each change of the firmware, together with
// `FIRMWARE_VERSION` in `src-tauri/src/device.rs`.
#define STACKKEY_FIRMWARE 1

#undef DEVICE_VER
#ifdef KEYBOARD_drop_thekey_v1
#    define DEVICE_VER (0x0100 + STACKKEY_FIRMWARE)
#else
#    define DEVICE_VER (0x0200 + STACKKEY_FIRMWARE)
#endif
