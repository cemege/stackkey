// SPDX-License-Identifier: GPL-2.0-or-later
//
// The small part of QMK that `keymap.c` uses, for the test on a computer.
#pragma once

#include <stdbool.h>
#include <stdint.h>
#include <string.h>

#define PROGMEM
#define MATRIX_ROWS 1
#define MATRIX_COLS 3
#define LAYOUT(a, b, c) {{a, b, c}}
#define memcmp_P memcmp

enum keycodes { KC_TRNS = 1, KC_C = 0x06, KC_V = 0x19, KC_F16 = 0x6B, KC_F17, KC_F18, KC_MPLY = 0xAE, UG_TOGG = 0x7820, UG_NEXT, SAFE_RANGE = 0x7E40 };
#define LCTL(key) (0x0100 | (key))
#define LGUI(key) (0x0800 | (key))

typedef enum { OS_UNSURE, OS_LINUX, OS_WINDOWS, OS_MACOS, OS_IOS } os_variant_t;
os_variant_t detected_host_os(void);

uint32_t timer_read32(void);
#define timer_elapsed32(last) (timer_read32() - (last))

typedef struct {
    struct {
        bool pressed;
    } event;
} keyrecord_t;

extern uint32_t layer_state;
#define IS_LAYER_ON(layer) (layer_state >> (layer) & 1)
#define layer_on(layer) (layer_state |= 1U << (layer))
#define layer_off(layer) (layer_state &= ~(1U << (layer)))

void     tap_code_delay(uint8_t code, uint16_t delay);
void     tap_code16_delay(uint16_t code, uint16_t delay);
void     reset_keyboard(void);
uint32_t eeconfig_read_user(void);
void     eeconfig_update_user(uint32_t value);

#define RGBLIGHT_LIMIT_VAL 255
#define RGBLIGHT_MODE_RAINBOW_MOOD 6
void rgblight_enable(void);
void rgblight_mode(uint8_t mode);
void rgblight_sethsv(uint8_t hue, uint8_t sat, uint8_t val);
