// SPDX-License-Identifier: GPL-2.0-or-later
//
// StackKey layout for the Drop + Stack Overflow "The Key" (V1 and V2).
//
// While the StackKey app runs, the keys send F16 to F18, and the app does the tasks. Most
// keyboards do not have these keys. Thus the tasks do not use keys of the primary keyboard.
// Without the app, the keys do play/pause, copy and paste.
//
// While the Stack Overflow key is held, C sets the lights to on or off and V changes the
// light effect. This is the same with and without the app.
#include QMK_KEYBOARD_H

enum layers { ALONE, TASKS, LIGHTS };
enum keys { COPY = SAFE_RANGE, PASTE };

const uint16_t PROGMEM keymaps[][MATRIX_ROWS][MATRIX_COLS] = {
    [ALONE]  = LAYOUT(KC_MPLY, COPY, PASTE),
    [TASKS]  = LAYOUT(KC_F16, KC_F17, KC_F18),
    [LIGHTS] = LAYOUT(KC_TRNS, UG_TOGG, UG_NEXT)
};

// How long the computer sees a key that the firmware presses. A shorter time is not
// visible on the 3D model.
#define TAP_MS 50

// The user pressed a light key while the Stack Overflow key was held.
static bool light_key_used = false;

// Copy and paste use Cmd on a Mac and Ctrl on all other computers.
static void tap_with_command_key(uint8_t key) {
    os_variant_t os    = detected_host_os();
    bool         apple = os == OS_MACOS || os == OS_IOS;
    tap_code16_delay(apple ? LGUI(key) : LCTL(key), TAP_MS);
}

// The keyboard cannot know at the press if a light key comes next. Thus it sends the
// code of the Stack Overflow key at the release, and only if there was no light key.
static void stack_overflow_key(uint16_t keycode, bool pressed) {
    if (pressed) {
        light_key_used = false;
        layer_on(LIGHTS);
        return;
    }
    layer_off(LIGHTS);
    if (!light_key_used) {
        tap_code_delay(keycode, TAP_MS);
    }
}

bool process_record_user(uint16_t keycode, keyrecord_t *record) {
    bool pressed = record->event.pressed;
    switch (keycode) {
        case KC_MPLY:
        case KC_F16:
            stack_overflow_key(keycode, pressed);
            return false;
        case COPY:
            if (pressed) tap_with_command_key(KC_C);
            return false;
        case PASTE:
            if (pressed) tap_with_command_key(KC_V);
            return false;
        default:
            if (pressed && IS_LAYER_ON(LIGHTS)) light_key_used = true;
            return true;
    }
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
enum commands { COMMAND_BOOTLOADER = 1, COMMAND_APP_RUNS, COMMAND_APP_STOPS };

// The keyboard obeys a command only if this full text follows it. Thus a report for a
// different device cannot start a command accidentally.
static const uint8_t COMMAND_TEXT[] PROGMEM = "StackKey";

// The app sends COMMAND_APP_RUNS each second. If it stops without a message, for example
// because of a crash, the keys go back to copy and paste after this time.
#define APP_TIMEOUT_MS 5000

static uint32_t last_app_message = 0;

void raw_hid_receive(uint8_t *data, uint8_t length) {
    if (length <= sizeof(COMMAND_TEXT) || memcmp_P(data + 1, COMMAND_TEXT, sizeof(COMMAND_TEXT)) != 0) {
        return;
    }
    switch (data[0]) {
        case COMMAND_BOOTLOADER:
            reset_keyboard();
            break;
        case COMMAND_APP_RUNS:
            last_app_message = timer_read32();
            layer_on(TASKS);
            break;
        case COMMAND_APP_STOPS:
            layer_off(TASKS);
            break;
    }
}

void housekeeping_task_user(void) {
    if (IS_LAYER_ON(TASKS) && timer_elapsed32(last_app_message) > APP_TIMEOUT_MS) {
        layer_off(TASKS);
    }
}
