import { beforeEach, expect, test, vi } from "vitest";
import { COLOR_TIME, COLORS, cycleHue, hueAt, loadLight, saveLight } from "./light";

const CYCLE = COLORS.length * COLOR_TIME;
let saved: Map<string, string>;

beforeEach(() => {
  saved = new Map();
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => saved.get(key) ?? null,
    setItem: (key: string, value: string) => saved.set(key, value),
  });
  return () => vi.unstubAllGlobals();
});

test("the cycle shows each color in sequence for the same time", () => {
  const seen = COLORS.map((_, i) => cycleHue(i * COLOR_TIME));
  expect(seen).toEqual([200, 235, 270, 315, 0, 25, 52, 120]);
});

test("the cycle has no jumps, also where it starts again", () => {
  const step = 0.05;
  for (let time = 0; time < CYCLE * 2; time += step) {
    const change = (cycleHue(time + step) - cycleHue(time) + 360) % 360;
    expect(change).toBeGreaterThan(0);
    expect(change).toBeLessThan(2);
  }
});

test("the cycle goes one time around the color circle", () => {
  expect(cycleHue(CYCLE)).toBe(cycleHue(0));
  expect(cycleHue(CYCLE - COLOR_TIME / 2)).toBe(160);
});

test("one color does not change with time", () => {
  expect(hueAt({ mode: "single", hue: 42 }, 0)).toBe(42);
  expect(hueAt({ mode: "single", hue: 42 }, 9)).toBe(42);
  expect(hueAt({ mode: "single", hue: null }, 9)).toBeNull();
  expect(hueAt({ mode: "cycle", hue: 42 }, 0)).toBe(200);
});

test("the app remembers the light", () => {
  expect(loadLight()).toEqual({ mode: "cycle", hue: 200 });
  for (const light of [{ mode: "single", hue: 315 }, { mode: "single", hue: null }, { mode: "cycle", hue: 0 }] as const) {
    saveLight(light);
    expect(loadLight()).toEqual(light);
  }
});

test.each(["not JSON", "null", "[]", '"single"', '{"mode":"other","hue":360}', '{"hue":-1}', '{"hue":"red"}'])(
  "an incorrect saved value gives the default light: %s",
  (value) => {
    saved.set("light", value);
    expect(loadLight()).toEqual({ mode: "cycle", hue: 200 });
  },
);
