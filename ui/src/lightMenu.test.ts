// @vitest-environment happy-dom
import { afterEach, expect, test, vi } from "vitest";
import { setLanguage } from "./language";
import type { Light } from "./light";
import { LightMenu } from "./lightMenu";

function setup(light: Light = { mode: "cycle", hue: 200 }) {
  const changed = vi.fn();
  const menu = new LightMenu(light, changed);
  document.body.append(menu.element);
  const find = <T extends HTMLElement>(selector: string) => menu.element.querySelector<T>(selector)!;
  return {
    changed,
    menu,
    button: find<HTMLButtonElement>(".chip"),
    popup: find(".light-menu"),
    colors: find(".colors"),
    modes: [...menu.element.querySelectorAll<HTMLButtonElement>(".modes button")],
    swatches: [...menu.element.querySelectorAll<HTMLButtonElement>(".swatch")],
    slider: find<HTMLInputElement>(".hue"),
  };
}

afterEach(() => {
  setLanguage("en");
  document.body.replaceChildren();
});

test("the colors show only for one color", () => {
  const { modes, colors, changed } = setup();
  expect(colors.hidden).toBe(true);
  modes[1]!.click();
  expect(colors.hidden).toBe(false);
  expect(modes[1]!.getAttribute("aria-pressed")).toBe("true");
  expect(changed).toHaveBeenLastCalledWith({ mode: "single", hue: 200 });
  modes[0]!.click();
  expect(colors.hidden).toBe(true);
  expect(changed).toHaveBeenLastCalledWith({ mode: "cycle", hue: 200 });
});

test("the user selects a color with a swatch or the slider", () => {
  const { swatches, slider, changed } = setup({ mode: "single", hue: 200 });
  swatches[4]!.click();
  expect(changed).toHaveBeenLastCalledWith({ mode: "single", hue: 0 });
  expect(slider.value).toBe("0");
  swatches.at(-1)!.click();
  expect(changed).toHaveBeenLastCalledWith({ mode: "single", hue: null });
  slider.value = "77";
  slider.dispatchEvent(new Event("input"));
  expect(changed).toHaveBeenLastCalledWith({ mode: "single", hue: 77 });
  expect(swatches.some((s) => s.getAttribute("aria-pressed") === "true")).toBe(false);
});

test("the menu shows a light from a different program", () => {
  const { menu, modes, colors, slider, changed } = setup();
  menu.set({ mode: "single", hue: 120 });
  expect(modes[1]!.getAttribute("aria-pressed")).toBe("true");
  expect(colors.hidden).toBe(false);
  expect(slider.value).toBe("120");
  expect(changed).not.toHaveBeenCalled();
});

test("a click outside or Escape closes the menu", () => {
  const { button, popup } = setup();
  const outside = vi.fn();
  document.body.addEventListener("keydown", outside, { once: true });
  button.click();
  expect(popup.hidden).toBe(false);
  expect(button.getAttribute("aria-expanded")).toBe("true");
  popup.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  expect(popup.hidden).toBe(true);
  expect(outside).not.toHaveBeenCalled();

  button.click();
  popup.dispatchEvent(new Event("pointerdown", { bubbles: true }));
  expect(popup.hidden).toBe(false);
  document.body.dispatchEvent(new Event("pointerdown", { bubbles: true }));
  expect(popup.hidden).toBe(true);
});

test("the texts follow the language", () => {
  const { menu, button, swatches } = setup();
  expect(button.title).toBe("Light");
  setLanguage("tr");
  menu.translate();
  expect(button.title).toBe("Işık");
  expect(swatches[2]!.getAttribute("aria-label")).toBe("Mor");
});
