// SPDX-License-Identifier: GPL-2.0-or-later
//
// Tests the logic of `keymap.c` on a computer. From the `firmware` directory:
//
//     cc -Wall -Wextra -Werror -DQMK_KEYBOARD_H='"test/qmk.h"' -I. test/test.c -o /tmp/keymap && /tmp/keymap
#include <stdio.h>
#include <stdlib.h>

#include "../keymap.c"

#define CHECK(condition)                                          \
    do {                                                          \
        if (!(condition)) {                                       \
            printf("line %d failed: %s\n", __LINE__, #condition); \
            exit(1);                                              \
        }                                                         \
    } while (0)

enum { LOGO, C, V };

uint32_t        layer_state = 0;
static uint32_t memory      = 0;
static int      resets      = 0;
static int      defaults    = 0;

// The number of times that each key code had an effect.
static int f16, f17, f18, toggles, steps;

void tap_code_delay(uint8_t code, uint16_t delay) {
    CHECK(code == KC_F16 && delay > 0);
    f16++;
}
void reset_keyboard(void) { resets++; }
uint32_t eeconfig_read_user(void) { return memory; }
void eeconfig_update_user(uint32_t value) { memory = value; }
void rgblight_enable(void) { defaults++; }
void rgblight_mode(uint8_t mode) { CHECK(mode == RGBLIGHT_MODE_RAINBOW_MOOD); }
void rgblight_sethsv(uint8_t hue, uint8_t sat, uint8_t val) { CHECK(hue == 0 && sat == 255 && val == 255); }

// QMK sends the release of a key to the layer where the press was.
static uint16_t pressed[MATRIX_COLS];

static void press(int key) {
    uint16_t code = keymaps[layer_state ? LIGHTS : TASKS][0][key];
    if (code == KC_TRNS) code = keymaps[TASKS][0][key];
    pressed[key]       = code;
    keyrecord_t record = {{true}};
    if (!process_record_user(code, &record)) return;
    f17 += code == KC_F17;
    f18 += code == KC_F18;
    toggles += code == UG_TOGG;
    steps += code == UG_NEXT;
    CHECK(code != KC_F16);
}

static void release(int key) {
    keyrecord_t record = {{false}};
    process_record_user(pressed[key], &record);
}

static void expect(int logo, int c, int v, int toggle, int step) {
    CHECK(f16 == logo && f17 == c && f18 == v && toggles == toggle && steps == step);
    CHECK(layer_state == 0);
    f16 = f17 = f18 = toggles = steps = 0;
}

static void test_keys(void) {
    // Each key alone starts its task, one time.
    press(LOGO), release(LOGO), expect(1, 0, 0, 0, 0);
    press(C), release(C), expect(0, 1, 0, 0, 0);
    press(V), release(V), expect(0, 0, 1, 0, 0);

    // The light keys do not start a task.
    press(LOGO), press(C), release(C), release(LOGO), expect(0, 0, 0, 1, 0);
    press(LOGO), press(V), release(V), press(V), release(V), release(LOGO), expect(0, 0, 0, 0, 2);
    // The user releases the Stack Overflow key first.
    press(LOGO), press(C), release(LOGO), release(C), expect(0, 0, 0, 1, 0);
    // The subsequent press starts its task again.
    press(LOGO), release(LOGO), expect(1, 0, 0, 0, 0);
    // C was already down before the Stack Overflow key.
    press(C), press(LOGO), release(C), release(LOGO), expect(1, 1, 0, 0, 0);
}

static void test_settings(void) {
    memory = 0x1234;
    keyboard_post_init_user();
    CHECK(defaults == 1);
    // The settings of the user stay after the first start.
    keyboard_post_init_user();
    CHECK(defaults == 1);
}

static void test_bootloader_command(void) {
    uint8_t report[32] = "\x01StackKey";
    raw_hid_receive(report, 5);
    report[3] = 'X';
    raw_hid_receive(report, sizeof(report));
    CHECK(resets == 0);
    report[3] = 'a';
    raw_hid_receive(report, sizeof(report));
    CHECK(resets == 1);
}

int main(void) {
    test_keys();
    test_settings();
    test_bootloader_command();
    puts("All keymap tests passed");
    return 0;
}
