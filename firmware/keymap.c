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
#include "raw_hid.h"
#include "ws2812.h"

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
// `crates/stackkey-device` must have the same values.
enum commands { COMMAND_BOOTLOADER = 1, COMMAND_APP_RUNS, COMMAND_APP_STOPS, COMMAND_LIGHTS, COMMAND_COLORS };

// The keyboard obeys a command only if this full text follows it. Thus a report for a
// different device cannot start a command accidentally.
static const uint8_t COMMAND_TEXT[] PROGMEM = "StackKey";

// The app sends COMMAND_APP_RUNS each second. If it stops without a message, for example
// because of a crash, the keys go back to copy and paste after this time.
#define APP_TIMEOUT_MS 5000

static uint32_t last_app_message = 0;

// The light effects that the computer can select. The number of an effect is its position,
// which starts at 1. The list must be in the sequence of the QMK modes. Most effects have
// more than one QMK mode, for example with different speeds. The list has the first one.
static const uint8_t EFFECTS[] PROGMEM = {
    RGBLIGHT_MODE_STATIC_LIGHT,
    RGBLIGHT_MODE_BREATHING,
    RGBLIGHT_MODE_RAINBOW_MOOD,
    RGBLIGHT_MODE_RAINBOW_SWIRL,
    RGBLIGHT_MODE_SNAKE,
    RGBLIGHT_MODE_KNIGHT,
    RGBLIGHT_MODE_CHRISTMAS,
    RGBLIGHT_MODE_STATIC_GRADIENT,
    RGBLIGHT_MODE_RGB_TEST,
    RGBLIGHT_MODE_ALTERNATING,
    RGBLIGHT_MODE_TWINKLE,
};

// Returns the first QMK mode of an effect, or of the end of the list.
static uint8_t first_mode(uint8_t effect) {
    return effect > sizeof(EFFECTS) ? RGBLIGHT_MODES + 1 : pgm_read_byte(&EFFECTS[effect - 1]);
}

// Returns the number of the effect, or 0 if the lights are off.
static uint8_t current_effect(void) {
    uint8_t mode   = rgblight_get_mode();
    uint8_t effect = 0;
    while (effect < sizeof(EFFECTS) && first_mode(effect + 1) <= mode) effect++;
    return effect;
}

// The data of COMMAND_LIGHTS, after COMMAND_TEXT. The answer has the same positions, but
// CHANGES is 0. A command without changes only gets the answer. VARIANT selects one of the
// QMK modes of the effect. It starts at 0 and CHANGE_EFFECT applies also to it.
enum light_data { CHANGES, POWER, EFFECT, HUE, SATURATION, BRIGHTNESS, VARIANT, LIGHT_DATA_SIZE };
enum light_changes { CHANGE_POWER = 1, CHANGE_EFFECT = 2, CHANGE_COLOR = 4, CHANGE_BRIGHTNESS = 8 };

// A change of the effect, the color or the brightness also sets the lights to on.
static void change_lights(const uint8_t *data) {
    uint8_t changes = data[CHANGES];
    if (!changes) return;
    if ((changes & CHANGE_POWER) && !data[POWER]) {
        rgblight_disable();
        return;
    }
    if (!rgblight_is_enabled()) rgblight_enable_noeeprom();
    uint8_t effect = data[EFFECT];
    if ((changes & CHANGE_EFFECT) && effect >= 1 && effect <= sizeof(EFFECTS)) {
        uint8_t first = first_mode(effect);
        if (data[VARIANT] < first_mode(effect + 1) - first) rgblight_mode_noeeprom(first + data[VARIANT]);
    }
    bool color      = changes & CHANGE_COLOR;
    bool brightness = changes & CHANGE_BRIGHTNESS;
    // This function also writes all light settings to the memory, one time.
    rgblight_sethsv(color ? data[HUE] : rgblight_get_hue(),
                    color ? data[SATURATION] : rgblight_get_sat(),
                    brightness ? data[BRIGHTNESS] : rgblight_get_val());
}

static void read_lights(uint8_t *data) {
    uint8_t effect   = current_effect();
    data[CHANGES]    = 0;
    data[POWER]      = rgblight_is_enabled();
    data[EFFECT]     = effect;
    data[HUE]        = rgblight_get_hue();
    data[SATURATION] = rgblight_get_sat();
    data[BRIGHTNESS] = rgblight_get_val();
    data[VARIANT]    = effect ? rgblight_get_mode() - first_mode(effect) : 0;
}

// QMK has no header for these two. The first one has the colors that the driver sends to the
// LEDs, and the second one gives the place of an LED in it.
extern ws2812_led_t ws2812_leds[];
uint8_t             rgblight_led_index(uint8_t index);

// Copies the colors that the LEDs have at this moment. The data of COMMAND_COLORS is the number
// of LEDs, then red, green and blue for each LED in the sequence of the light effects.
static void read_colors(uint8_t *data) {
    *data++ = RGBLIGHT_LED_COUNT;
    for (uint8_t i = 0; i < RGBLIGHT_LED_COUNT; i++) {
        const ws2812_led_t *led = &ws2812_leds[rgblight_led_index(i)];
        *data++ = led->r;
        *data++ = led->g;
        *data++ = led->b;
    }
}

void raw_hid_receive(uint8_t *data, uint8_t length) {
    uint8_t *light_data = data + 1 + sizeof(COMMAND_TEXT);
    if (length < 1 + sizeof(COMMAND_TEXT) + 1 + 3 * RGBLIGHT_LED_COUNT || memcmp_P(data + 1, COMMAND_TEXT, sizeof(COMMAND_TEXT)) != 0) {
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
        case COMMAND_LIGHTS:
            change_lights(light_data);
            read_lights(light_data);
            raw_hid_send(data, length);
            break;
        case COMMAND_COLORS:
            read_colors(light_data);
            raw_hid_send(data, length);
            break;
    }
}

void housekeeping_task_user(void) {
    if (IS_LAYER_ON(TASKS) && timer_elapsed32(last_app_message) > APP_TIMEOUT_MS) {
        layer_off(TASKS);
    }
}
