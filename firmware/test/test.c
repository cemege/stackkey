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

static uint32_t clock_ms     = 0;
static os_variant_t computer = OS_WINDOWS;

// The key codes that the computer got since the last check.
static uint16_t sent[8];
static int      sent_count = 0;

static void send(uint16_t code) {
    CHECK(sent_count < 8);
    sent[sent_count++] = code;
}

void tap_code16_delay(uint16_t code, uint16_t delay) {
    CHECK(delay > 0);
    send(code);
}
void         tap_code_delay(uint8_t code, uint16_t delay) { tap_code16_delay(code, delay); }
os_variant_t detected_host_os(void) { return computer; }
uint32_t     timer_read32(void) { return clock_ms; }
void reset_keyboard(void) { resets++; }
uint32_t eeconfig_read_user(void) { return memory; }
void eeconfig_update_user(uint32_t value) { memory = value; }
void rgblight_enable(void) { defaults++; }
void rgblight_mode(uint8_t mode) { CHECK(mode == RGBLIGHT_MODE_RAINBOW_MOOD); }
void rgblight_sethsv(uint8_t hue, uint8_t sat, uint8_t val) { CHECK(hue == 0 && sat == 255 && val == 255); }

// QMK sends the release of a key to the layer where the press was.
static uint16_t pressed[MATRIX_COLS];

static void press(int key) {
    uint16_t code = KC_TRNS;
    for (int layer = LIGHTS; code == KC_TRNS; layer--) {
        if (layer == ALONE || IS_LAYER_ON(layer)) code = keymaps[layer][0][key];
    }
    pressed[key]       = code;
    keyrecord_t record = {{true}};
    if (process_record_user(code, &record)) send(code);
}

static void release(int key) {
    keyrecord_t record = {{false}};
    process_record_user(pressed[key], &record);
}

static void tap(int key) { press(key), release(key); }

// Compares the codes with `codes`, which ends with 0.
static void expect_codes(int line, const uint16_t *codes) {
    int count = 0;
    while (codes[count]) count++;
    if (count != sent_count || memcmp(codes, sent, count * sizeof(*codes)) != 0) {
        printf("line %d failed: got", line);
        for (int i = 0; i < sent_count; i++) printf(" %#x", sent[i]);
        puts("");
        exit(1);
    }
    CHECK(!IS_LAYER_ON(LIGHTS));
    sent_count = 0;
}
#define EXPECT(...) expect_codes(__LINE__, (const uint16_t[]){__VA_ARGS__ __VA_OPT__(,) 0})

static void command(uint8_t code) {
    uint8_t report[32] = " StackKey";
    report[0]          = code;
    raw_hid_receive(report, sizeof(report));
}

static void wait(uint32_t ms) {
    clock_ms += ms;
    housekeeping_task_user();
}

static void test_keys_without_the_app(void) {
    tap(LOGO), tap(C), tap(V);
    EXPECT(KC_MPLY, LCTL(KC_C), LCTL(KC_V));
    computer = OS_MACOS;
    tap(C), tap(V);
    EXPECT(LGUI(KC_C), LGUI(KC_V));
    computer = OS_UNSURE;
    tap(C);
    EXPECT(LCTL(KC_C));
}

static void test_keys_with_the_app(void) {
    command(COMMAND_APP_RUNS);
    tap(LOGO), tap(C), tap(V);
    EXPECT(KC_F16, KC_F17, KC_F18);
    // C was already down before the Stack Overflow key.
    press(C), press(LOGO), release(C), release(LOGO);
    EXPECT(KC_F17, KC_F16);
    command(COMMAND_APP_STOPS);
}

static void test_light_keys(void) {
    for (int app = 0; app <= 1; app++) {
        command(app ? COMMAND_APP_RUNS : COMMAND_APP_STOPS);
        uint16_t logo = app ? KC_F16 : KC_MPLY;
        press(LOGO), tap(C), release(LOGO);
        EXPECT(UG_TOGG);
        press(LOGO), tap(V), tap(V), release(LOGO);
        EXPECT(UG_NEXT, UG_NEXT);
        // The user releases the Stack Overflow key first.
        press(LOGO), press(C), release(LOGO), release(C);
        EXPECT(UG_TOGG);
        // The subsequent press has its usual function again.
        press(LOGO);
        CHECK(sent_count == 0);
        release(LOGO);
        EXPECT(logo);
    }
    command(COMMAND_APP_STOPS);
}

static void test_start_and_end_of_the_app(void) {
    // The messages of the app keep the tasks on.
    for (int second = 0; second < 20; second++) command(COMMAND_APP_RUNS), wait(1000);
    tap(C);
    EXPECT(KC_F17);
    // The app crashed.
    wait(APP_TIMEOUT_MS);
    tap(C);
    EXPECT(LCTL(KC_C));
    // The app starts again and then closes correctly. The clock starts at zero again.
    clock_ms = UINT32_MAX - 500;
    command(COMMAND_APP_RUNS), wait(1000), tap(C);
    command(COMMAND_APP_STOPS), tap(C);
    EXPECT(KC_F17, LCTL(KC_C));
}

static void test_held_keys_during_the_change(void) {
    // The function of a key is the one at its press.
    press(LOGO), command(COMMAND_APP_RUNS), release(LOGO);
    EXPECT(KC_MPLY);
    press(C), command(COMMAND_APP_STOPS), release(C), tap(C);
    EXPECT(KC_F17, LCTL(KC_C));
    press(C), command(COMMAND_APP_RUNS), release(C), tap(C);
    EXPECT(LCTL(KC_C), KC_F17);
    // The lights stay available.
    press(LOGO), command(COMMAND_APP_STOPS), tap(C), release(LOGO), tap(LOGO);
    EXPECT(UG_TOGG, KC_MPLY);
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
    CHECK(!IS_LAYER_ON(TASKS));
    report[3] = 'a';
    raw_hid_receive(report, sizeof(report));
    CHECK(resets == 1);
}

int main(void) {
    test_keys_without_the_app();
    test_keys_with_the_app();
    test_light_keys();
    test_start_and_end_of_the_app();
    test_held_keys_during_the_change();
    test_settings();
    test_bootloader_command();
    puts("All keymap tests passed");
    return 0;
}
