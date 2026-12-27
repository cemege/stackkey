// SPDX-License-Identifier: GPL-2.0-or-later
//
// StackKey layout for the Drop + Stack Overflow "The Key" (V1 and V2).
//
// Most keyboards do not have F16 to F18. Thus the tasks do not use the Ctrl, C
// and V keys of the primary keyboard.
#include QMK_KEYBOARD_H

//
// While the Stack Overflow key is held, C sets the lights to on or off and V changes the
// light effect, the same as with the factory firmware.
enum layers { TASKS, LIGHTS };

const uint16_t PROGMEM keymaps[][MATRIX_ROWS][MATRIX_COLS] = {
    [TASKS]  = LAYOUT(KC_F16, KC_F17, KC_F18),
    [LIGHTS] = LAYOUT(KC_TRNS, UG_TOGG, UG_NEXT)
};

// How long the computer sees F16. A shorter time is not visible on the 3D model.
#define TAP_MS 50

// The user pressed a light key while the Stack Overflow key was held.
static bool light_key_used = false;

bool process_record_user(uint16_t keycode, keyrecord_t *record) {
    if (keycode != KC_F16) {
        if (record->event.pressed && IS_LAYER_ON(LIGHTS)) {
            light_key_used = true;
        }
        return true;
    }
    // The keyboard cannot know at the press if a light key comes next. Thus it sends
    // F16 at the release, and only if there was no light key.
    if (record->event.pressed) {
        light_key_used = false;
        layer_on(LIGHTS);
    } else {
        layer_off(LIGHTS);
        if (!light_key_used) {
            tap_code_delay(KC_F16, TAP_MS);
        }
    }
    return false;
}

// The first light effect: one color, which goes through all colors in 43 seconds
// (256 steps of 169 ms). The factory firmware does the same. The other two values are
// the QMK defaults.
const uint8_t RGBLED_RAINBOW_MOOD_INTERVALS[] PROGMEM = {169, 60, 30};

// The memory has this value ("SKey") if the light settings in it are ours.
#define SETTINGS_MARK 0x534B6579

void keyboard_post_init_user(void) {
    // QMK already read the settings. Keep them, but not those of a different firmware.
    if (eeconfig_read_user() == SETTINGS_MARK) {
        return;
    }
    rgblight_enable();
    rgblight_mode(RGBLIGHT_MODE_RAINBOW_MOOD);
    rgblight_sethsv(0, 255, RGBLIGHT_LIMIT_VAL);
    eeconfig_update_user(SETTINGS_MARK);
}

// Commands from the StackKey app, on the "raw HID" interface. `rules.mk` adds this
// interface, and the app also uses it to know that this firmware is installed.
// `src-tauri/src/device.rs` must have the same values.
#define COMMAND_BOOTLOADER 0x01

// The keyboard starts its bootloader only after this full text. Thus a command
// for a different program cannot start it accidentally.
static const uint8_t BOOTLOADER_TEXT[] PROGMEM = "StackKey";

void raw_hid_receive(uint8_t *data, uint8_t length) {
    if (length > sizeof(BOOTLOADER_TEXT) && data[0] == COMMAND_BOOTLOADER &&
        memcmp_P(data + 1, BOOTLOADER_TEXT, sizeof(BOOTLOADER_TEXT)) == 0) {
        reset_keyboard();
    }
}
