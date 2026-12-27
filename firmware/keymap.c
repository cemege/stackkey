// SPDX-License-Identifier: GPL-2.0-or-later
//
// StackKey layout for the Drop + Stack Overflow "The Key" (V1 and V2).
//
// Few keyboards have F16 to F18, so tasks bound to them do not clash with the
// Ctrl, C and V of the main keyboard.
#include QMK_KEYBOARD_H

const uint16_t PROGMEM keymaps[][MATRIX_ROWS][MATRIX_COLS] = {
    [0] = LAYOUT(KC_F16, KC_F17, KC_F18)
};

// The light the pad ships with: one colour going round the wheel in 43 seconds,
// 256 steps of 169 ms. The other two values are QMK's defaults.
const uint8_t RGBLED_RAINBOW_MOOD_INTERVALS[] PROGMEM = {169, 60, 30};

void keyboard_post_init_user(void) {
    // Settings saved by the previous firmware may mean something else in this one.
    rgblight_enable_noeeprom();
    rgblight_mode_noeeprom(RGBLIGHT_MODE_RAINBOW_MOOD);
    rgblight_sethsv_noeeprom(0, 255, RGBLIGHT_LIMIT_VAL);
}
