// SPDX-License-Identifier: GPL-2.0-or-later
//
// StackKey layout for the Drop + Stack Overflow "The Key" (V1 and V2).
//
// Most keyboards do not have F16 to F18. Thus the tasks do not use the Ctrl, C
// and V keys of the primary keyboard.
#include QMK_KEYBOARD_H

const uint16_t PROGMEM keymaps[][MATRIX_ROWS][MATRIX_COLS] = {
    [0] = LAYOUT(KC_F16, KC_F17, KC_F18)
};

// The factory light effect: one color, which goes through all colors in 43
// seconds (256 steps of 169 ms). The other two values are the QMK defaults.
const uint8_t RGBLED_RAINBOW_MOOD_INTERVALS[] PROGMEM = {169, 60, 30};

void keyboard_post_init_user(void) {
    // Do not use the saved settings. The factory firmware can use other values.
    rgblight_enable_noeeprom();
    rgblight_mode_noeeprom(RGBLIGHT_MODE_RAINBOW_MOOD);
    rgblight_sethsv_noeeprom(0, 255, RGBLIGHT_LIMIT_VAL);
}
