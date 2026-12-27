// @vitest-environment happy-dom
import { afterEach, expect, test, vi } from "vitest";
import type { Light } from "./light";
import { openLights } from "./lightWindow";

function setup(model: Light = { mode: "cycle", hue: 200 }) {
  const changeModel = vi.fn();
  const openSetup = vi.fn();
  const request = vi.fn(() => Promise.reject("oldFirmware"));
  const set = openLights({ model, changeModel, request, openSetup });
  const dialog = document.querySelector("dialog")!;
  const modes = [...dialog.querySelectorAll<HTMLButtonElement>(".model-light .modes button")];
  const colors = dialog.querySelector<HTMLElement>(".model-light .colors")!;
  return { changeModel, openSetup, set, dialog, modes, colors };
}

afterEach(() => document.querySelector("dialog")?.close());

test("the colors of the model show only for one color", () => {
  const { modes, colors, changeModel } = setup();
  expect(colors.hidden).toBe(true);
  modes[1]!.click();
  expect(colors.hidden).toBe(false);
  expect(modes[1]!.getAttribute("aria-pressed")).toBe("true");
  expect(changeModel).toHaveBeenLastCalledWith({ mode: "single", hue: 200 });
  colors.querySelector<HTMLButtonElement>(".swatch:last-child")!.click();
  expect(changeModel).toHaveBeenLastCalledWith({ mode: "single", hue: null });
  modes[0]!.click();
  expect(colors.hidden).toBe(true);
  expect(changeModel).toHaveBeenLastCalledWith({ mode: "cycle", hue: null });
});

test("the window shows a light of the model from a different program", () => {
  const { set, modes, colors, changeModel } = setup();
  set({ mode: "single", hue: 120 });
  expect(modes[1]!.getAttribute("aria-pressed")).toBe("true");
  expect(colors.querySelector<HTMLInputElement>(".hue")!.value).toBe("120");
  expect(changeModel).not.toHaveBeenCalled();
});

test("the setup replaces this window", async () => {
  const { dialog, openSetup } = setup();
  const button = dialog.querySelector<HTMLButtonElement>(".primary")!;
  await vi.waitFor(() => expect(button.hidden).toBe(false));
  button.click();
  expect(openSetup).toHaveBeenCalledOnce();
  expect(document.querySelector("dialog")).toBeNull();
});

test("the close button closes the window", () => {
  setup().dialog.querySelector<HTMLButtonElement>(".icon")!.click();
  expect(document.querySelector("dialog")).toBeNull();
});
