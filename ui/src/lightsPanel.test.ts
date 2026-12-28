// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { LightRequest, Lights, LightsProblem } from "./keyboardLights";
import { LightsPanel } from "./lightsPanel";

const RED: Lights = { power: "on", effect: "solid", color: "ff0000", brightness: 60 };

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

/** Simulates a keyboard that starts with `lights`, or that has a problem. */
async function setup(start: Lights | LightsProblem) {
  let state = start;
  const changes: LightRequest[] = [];
  const request = vi.fn(async (request: LightRequest) => {
    if (request !== "read") changes.push(request);
    if (typeof state === "string") throw state;
    if (request === "off") state = { power: "off" };
    if (typeof request === "object") state = { power: "on", ...(request.on.effect ? request.on : (RED as object)) };
    return state;
  });
  const openSetup = vi.fn();
  const connected = vi.fn();
  const panel = new LightsPanel({ request, openSetup, connected });
  document.body.replaceChildren(panel.element);
  const find = <T extends HTMLElement>(selector: string) => panel.element.querySelector<T>(selector)!;
  const effect = (name: string) =>
    [...panel.element.querySelectorAll<HTMLButtonElement>(".effects button")].find(
      (button) => button.querySelector("strong")!.textContent === name,
    )!;
  const move = (selector: string, value: number) => {
    const input = find<HTMLInputElement>(selector);
    input.value = String(value);
    input.dispatchEvent(new Event("input"));
  };
  const settle = () => vi.advanceTimersByTimeAsync(300);
  /** The controls that the user sees. */
  const visible = () =>
    find(".light-options").hidden
      ? []
      : ["#light-speed", ".modes", "#light-range", "#light-random", ".colors", "#light-brightness"].filter(
          (selector) => !find(selector).closest("[hidden]"),
        );
  await settle();
  return {
    panel,
    request,
    changes,
    openSetup,
    connected,
    find,
    effect,
    move,
    settle,
    visible,
    set: (next: Lights | LightsProblem) => (state = next),
  };
}

test("the window shows the lights of the keyboard", async () => {
  const { effect, visible, find, changes } = await setup(RED);
  expect(find<HTMLInputElement>("#light-power").checked).toBe(true);
  expect(effect("One color").getAttribute("aria-pressed")).toBe("true");
  expect(effect("Snake").getAttribute("aria-pressed")).toBe("false");
  expect(visible()).toEqual([".colors", "#light-brightness"]);
  expect(find<HTMLInputElement>("#light-brightness").value).toBe("60");
  expect(changes).toEqual([]);
});

test("each effect shows only its options", async () => {
  const { effect, visible, settle } = await setup(RED);
  for (const [name, controls] of [
    ["Snake", ["#light-speed", ".modes", ".colors", "#light-brightness"]],
    ["Gradient", [".modes", "#light-range", ".colors", "#light-brightness"]],
    ["Christmas", []],
    ["Twinkle", ["#light-speed", "#light-random", ".colors", "#light-brightness"]],
    ["Breathing", ["#light-speed", ".colors"]],
  ] as const) {
    effect(name).click();
    expect(visible()).toEqual(controls);
    await settle();
    expect(visible()).toEqual(controls);
  }
});

test("a new effect keeps the color and the brightness", async () => {
  const { effect, changes, settle } = await setup(RED);
  effect("Rainbow").click();
  await settle();
  effect("Scanner").click();
  await settle();
  expect(changes).toEqual([
    { on: { effect: "rainbow-swirl", speed: 1, direction: "forward", brightness: 60 } },
    { on: { effect: "knight", speed: 1, color: "ff0000", brightness: 60 } },
  ]);
});

test("the user changes the options of the effect", async () => {
  const { effect, find, move, changes, settle, visible } = await setup(RED);
  effect("Twinkle").click();
  await settle();
  expect(find<HTMLInputElement>("#light-speed").max).toBe("3");
  move("#light-speed", 3);
  find<HTMLInputElement>("#light-random").click();
  await settle();
  expect(changes.at(-1)).toEqual({ on: { effect: "twinkle", speed: 3, randomColors: true, brightness: 60 } });
  expect(visible()).not.toContain(".colors");

  effect("Snake").click();
  find(".modes button:last-child").click();
  find(".swatch:last-child").click();
  await settle();
  expect(changes.at(-1)).toEqual({
    on: { effect: "snake", speed: 1, direction: "reverse", color: "ffffff", brightness: 60 },
  });
});

test("a slider sends only its last value", async () => {
  const { move, changes, settle } = await setup(RED);
  for (const value of [50, 40, 30]) move("#light-brightness", value);
  await settle();
  expect(changes).toEqual([{ on: { effect: "solid", color: "ff0000", brightness: 30 } }]);
});

test("a change during a request is not lost", async () => {
  const { request, move, find, settle } = await setup(RED);
  let answer = (_: Lights) => {};
  request.mockImplementationOnce(() => new Promise((resolve) => (answer = resolve)));
  move("#light-brightness", 50);
  await settle();
  move("#light-brightness", 20);
  await settle();
  answer({ ...RED, brightness: 50 });
  await settle();
  expect(request).toHaveBeenLastCalledWith({ on: { effect: "solid", color: "ff0000", brightness: 20 } });
  expect(find<HTMLInputElement>("#light-brightness").value).toBe("20");
});

test("the user sets the lights to off and on", async () => {
  const { find, changes, settle, visible, effect } = await setup(RED);
  find<HTMLInputElement>("#light-power").click();
  await settle();
  expect(visible()).toEqual([]);
  expect(effect("One color").getAttribute("aria-pressed")).toBe("false");
  find<HTMLInputElement>("#light-power").click();
  await settle();
  expect(changes).toEqual(["off", { on: {} }]);
  expect(visible()).toEqual([".colors", "#light-brightness"]);
});

test("the window follows a change by the keys, and stops after it closes", async () => {
  const { panel, set, find, request } = await setup(RED);
  set({ power: "off" });
  await vi.advanceTimersByTimeAsync(2500);
  expect(find<HTMLInputElement>("#light-power").checked).toBe(false);
  panel.dispose();
  const calls = request.mock.calls.length;
  await vi.advanceTimersByTimeAsync(10_000);
  expect(request).toHaveBeenCalledTimes(calls);
});

test("a change before the window closes goes to the keyboard", async () => {
  const { panel, move, changes } = await setup(RED);
  move("#light-brightness", 10);
  panel.dispose();
  expect(changes).toEqual([{ on: { effect: "solid", color: "ff0000", brightness: 10 } }]);
});

test("a problem has an explanation and a way to the setup", async () => {
  for (const [problem, text, hasSetup] of [
    ["notConnected", "not connected", false],
    ["noFirmware", "does not have the StackKey firmware", true],
    ["oldFirmware", "too old", true],
    ["failed", "does not answer", false],
  ] as const) {
    const { find, openSetup, connected, set } = await setup(problem);
    expect(connected).toHaveBeenLastCalledWith(false);
    expect(find(".lights-problem").textContent).toContain(text);
    expect(find(".effects").hidden).toBe(true);
    const button = find<HTMLButtonElement>(".primary");
    expect(button.hidden).toBe(!hasSetup);
    button.click();
    expect(openSetup).toHaveBeenCalledTimes(1);
    // The user connects or updates the keyboard.
    set(RED);
    await vi.advanceTimersByTimeAsync(2500);
    expect(connected).toHaveBeenLastCalledWith(true);
    expect(find(".lights-problem").hidden).toBe(true);
    expect(find(".effects").hidden).toBe(false);
  }
});
