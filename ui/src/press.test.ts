import { beforeEach, expect, test, vi } from "vitest";
import { connectPresses } from "./press";

const model = { press: vi.fn() };
const sound = { down: vi.fn(), up: vi.fn() };
const presses = connectPresses(model, sound);

beforeEach(() => vi.clearAllMocks());

test("a press in the window moves the key and makes the sounds", () => {
  presses.screen("c", true);
  expect(model.press).toHaveBeenLastCalledWith("c", true);
  expect(sound.down).toHaveBeenCalledOnce();
  expect(sound.up).not.toHaveBeenCalled();

  presses.screen("c", false);
  expect(model.press).toHaveBeenLastCalledWith("c", false);
  expect(sound.down).toHaveBeenCalledOnce();
  expect(sound.up).toHaveBeenCalledOnce();
});

test("a press on the real keyboard moves the key without a sound", () => {
  presses.keyboard("logo", true);
  presses.keyboard("logo", false);
  expect(model.press.mock.calls).toEqual([
    ["logo", true],
    ["logo", false],
  ]);
  expect(sound.down).not.toHaveBeenCalled();
  expect(sound.up).not.toHaveBeenCalled();
});
