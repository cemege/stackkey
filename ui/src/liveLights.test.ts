// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { followLights, toLamps, type Rgb } from "./liveLights";

const RED: Rgb[] = [[255, 0, 0]];
let hidden = false;

beforeEach(() => {
  hidden = false;
  vi.useFakeTimers();
  vi.spyOn(document, "hidden", "get").mockImplementation(() => hidden);
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

test("the model gets new colors many times in a second", async () => {
  const show = vi.fn();
  const stop = followLights(async () => RED, show);
  await vi.advanceTimersByTimeAsync(1000);
  expect(show.mock.calls.length).toBeGreaterThan(50);
  expect(show).toHaveBeenLastCalledWith(RED);
  stop();
  const calls = show.mock.calls.length;
  await vi.advanceTimersByTimeAsync(1000);
  expect(show).toHaveBeenCalledTimes(calls);
});

test("a slow answer does not cause more requests", async () => {
  const read = vi.fn(() => new Promise<Rgb[]>((resolve) => setTimeout(() => resolve(RED), 500)));
  const stop = followLights(read, () => {});
  await vi.advanceTimersByTimeAsync(499);
  expect(read).toHaveBeenCalledTimes(1);
  stop();
});

test("the model finds a keyboard that connects later", async () => {
  let answer: () => Promise<Rgb[] | null> = async () => null;
  const show = vi.fn();
  const stop = followLights(() => answer(), show);
  await vi.advanceTimersByTimeAsync(0);
  expect(show).toHaveBeenLastCalledWith(null);
  answer = () => Promise.reject(new Error("failed"));
  await vi.advanceTimersByTimeAsync(1000);
  expect(show).toHaveBeenLastCalledWith(null);
  expect(show).toHaveBeenCalledTimes(2);
  answer = async () => RED;
  await vi.advanceTimersByTimeAsync(1000);
  expect(show).toHaveBeenLastCalledWith(RED);
  stop();
});

test("a hidden window does not read the colors", async () => {
  hidden = true;
  const read = vi.fn(async () => RED);
  const stop = followLights(read, () => {});
  await vi.advanceTimersByTimeAsync(5000);
  expect(read).not.toHaveBeenCalled();
  hidden = false;
  await vi.advanceTimersByTimeAsync(1000);
  expect(read).toHaveBeenCalled();
  stop();
});

test("each lamp has the color of its light", () => {
  expect(toLamps([[255, 0, 0], [0, 255, 0], [0, 0, 51]], 3)).toEqual([[1, 0, 0], [0, 1, 0], [0, 0, 0.2]]);
  expect(toLamps([[255, 255, 255]], 1)).toEqual([[0.5, 0.5, 0.5]]);
});

test("a keyboard with a different number of lights uses all lamps", () => {
  // V1 has two lights.
  expect(toLamps([[255, 0, 0], [0, 0, 255]], 5).map(([red]) => red)).toEqual([1, 1, 1, 0, 0]);
  expect(toLamps([], 2)).toEqual([[0, 0, 0], [0, 0, 0]]);
});
