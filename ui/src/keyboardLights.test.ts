import { expect, test } from "vitest";
import english from "../../locales/en.json";
import { EFFECTS, defaults, toColor, toHue } from "./keyboardLights";

test("each effect has a name and a description", () => {
  for (const { name } of EFFECTS) {
    expect(english).toHaveProperty([`effect.${name}`]);
    expect(english).toHaveProperty([`effect.${name}.about`]);
  }
});

test("the default values contain only the options of the effect", () => {
  const of = (name: string) => defaults(EFFECTS.find((effect) => effect.name === name)!);
  expect(of("solid")).toEqual({ effect: "solid" });
  expect(of("snake")).toEqual({ effect: "snake", speed: 1, direction: "forward" });
  expect(of("gradient")).toEqual({ effect: "gradient", direction: "forward", range: 5 });
  expect(of("twinkle")).toEqual({ effect: "twinkle", speed: 1, randomColors: false });
});

test("a hue becomes the color of the command line", () => {
  expect([0, 60, 120, 180, 240, 300, null].map(toColor)).toEqual([
    "ff0000",
    "ffff00",
    "00ff00",
    "00ffff",
    "0000ff",
    "ff00ff",
    "ffffff",
  ]);
  for (let hue = 0; hue < 360; hue++) {
    const distance = Math.abs(((toHue(toColor(hue))! - hue + 540) % 360) - 180);
    expect(distance).toBeLessThanOrEqual(2);
  }
});

test("a color button stays selected after the smaller precision of the keyboard", () => {
  // Blue is 200 degrees. The keyboard answers with the nearest of its 256 hues.
  expect(toHue("00a8ff")).toBe(200);
  expect(toHue("ff0006")).toBe(0);
  expect(toHue("808080")).toBeNull();
});
