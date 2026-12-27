// @vitest-environment happy-dom
import { afterEach, expect, test, vi } from "vitest";
import { ColorPicker } from "./colorPicker";
import { setLanguage } from "./language";

afterEach(() => setLanguage("en"));

function setup() {
  const changed = vi.fn();
  const picker = new ColorPicker(changed);
  const swatches = [...picker.element.querySelectorAll<HTMLButtonElement>(".swatch")];
  const slider = picker.element.querySelector<HTMLInputElement>(".hue")!;
  const pressed = () => swatches.filter((s) => s.getAttribute("aria-pressed") === "true").map((s) => s.title);
  return { changed, picker, swatches, slider, pressed };
}

test("the user selects a color with a swatch or the slider", () => {
  const { changed, swatches, slider, pressed } = setup();
  swatches[4]!.click();
  expect(changed).toHaveBeenLastCalledWith(0);
  expect(slider.value).toBe("0");
  expect(pressed()).toEqual(["Red"]);
  swatches.at(-1)!.click();
  expect(changed).toHaveBeenLastCalledWith(null);
  expect(pressed()).toEqual(["White"]);
  slider.value = "77";
  slider.dispatchEvent(new Event("input"));
  expect(changed).toHaveBeenLastCalledWith(77);
  expect(pressed()).toEqual([]);
});

test("a color from a different source is not a change of the user", () => {
  const { changed, picker, slider, pressed } = setup();
  picker.set(120);
  expect(slider.value).toBe("120");
  expect(pressed()).toEqual(["Green"]);
  expect(changed).not.toHaveBeenCalled();
});

test("the texts have the language of the user", () => {
  setLanguage("tr");
  expect(setup().swatches[2]!.getAttribute("aria-label")).toBe("Mor");
});
