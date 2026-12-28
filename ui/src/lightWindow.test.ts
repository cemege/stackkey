// @vitest-environment happy-dom
import { afterEach, expect, test, vi } from "vitest";
import type { Lights } from "./keyboardLights";
import type { Light } from "./light";
import { openLights } from "./lightWindow";

function setup(
  model: Light = { mode: "cycle", hue: 200 },
  request: () => Promise<Lights> = () => Promise.reject("oldFirmware"),
) {
  const changeModel = vi.fn();
  const openSetup = vi.fn();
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

test("the model has its own light only without a keyboard", async () => {
  const own = (dialog: Element) => dialog.querySelector(".model-light")!.closest<HTMLElement>("[hidden]");
  const first = setup();
  await vi.waitFor(() => expect(first.dialog.querySelector(".primary")!.closest("[hidden]")).toBeNull());
  expect(own(first.dialog)).toBeNull();
  first.dialog.close();
  const second = setup(undefined, async () => ({ power: "off" }));
  await vi.waitFor(() => expect(own(second.dialog)).not.toBeNull());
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
