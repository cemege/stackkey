import { expect, test } from "vitest";
import { ZOOM, zoomBy } from "./zoom";

const wheel = (deltaY: number, deltaMode = 0) => ({ deltaY, deltaMode });

test("the wheel makes the pad larger and smaller", () => {
  expect(zoomBy(1, wheel(-100))).toBeGreaterThan(1);
  expect(zoomBy(1, wheel(100))).toBeLessThan(1);
  expect(zoomBy(zoomBy(1, wheel(-100)), wheel(100))).toBeCloseTo(1);
});

test("the zoom stays in its limits", () => {
  let zoom = 1;
  for (let i = 0; i < 50; i++) zoom = zoomBy(zoom, wheel(-100));
  expect(zoom).toBe(ZOOM.max);
  for (let i = 0; i < 50; i++) zoom = zoomBy(zoom, wheel(100));
  expect(zoom).toBe(ZOOM.min);
});

test("a wheel that counts lines has almost the same effect", () => {
  expect(zoomBy(1, wheel(3, 1))).toBeCloseTo(zoomBy(1, wheel(100)), 2);
});
