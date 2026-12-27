import { Vector3 } from "three";
import { expect, test } from "vitest";
import { NODES, REACH, Rope } from "./rope";

const HELD = 0.3;

function pulled(offset: Vector3): Rope {
  const rope = new Rope();
  rope.grab(HELD);
  rope.pull(offset);
  for (let i = 0; i < 120; i++) rope.step(1 / 60);
  return rope;
}

test("the cable follows the pointer, and its ends do not move", () => {
  const rope = pulled(new Vector3(0, 0.5, 0));
  expect(rope.offset(HELD).y).toBeCloseTo(0.5, 1);
  expect(rope.offset(0).length()).toBe(0);
  expect(rope.offset(1).length()).toBe(0);
});

test("the cable follows its plug", () => {
  const rope = new Rope();
  rope.start.set(1, 0, 0);
  for (let i = 0; i < 600; i++) rope.step(1 / 60);
  expect(rope.offset(0).x).toBeCloseTo(1);
  expect(rope.offset(0.15).x).toBeGreaterThan(0.2);
  expect(rope.offset(1).length()).toBe(0);
});

test("the user cannot pull the cable farther than its reach", () => {
  expect(pulled(new Vector3(500, 0, 0)).offset(HELD).length()).toBeLessThanOrEqual(REACH);
});

test("a released cable swings past its initial position and then stops there", () => {
  const rope = pulled(new Vector3(0, 1, 0));
  rope.release();
  let lowest = 0;
  for (let i = 0; i < 600; i++) {
    rope.step(1 / 60);
    lowest = Math.min(lowest, rope.offset(HELD).y);
  }
  expect(lowest).toBeLessThan(-0.05);
  expect(rope.offset(HELD).length()).toBeLessThan(0.001);
});

test("a high damping stops the swing", () => {
  const rope = pulled(new Vector3(0, 1, 0));
  rope.release();
  let lowest = 0;
  for (let i = 0; i < 600; i++) {
    rope.step(1 / 60, 30);
    lowest = Math.min(lowest, rope.offset(HELD).y);
  }
  expect(lowest).toBeGreaterThan(-0.02);
});

test("the cable stays stable at 20 frames in a second", () => {
  const rope = new Rope();
  rope.grab(HELD);
  for (let i = 0; i < 200; i++) {
    rope.pull(new Vector3(i % 2 ? 3 : -3, 0, 0));
    rope.step(0.05);
  }
  expect(rope.nodes).toHaveLength(NODES);
  for (const node of rope.nodes) expect(node.length()).toBeLessThan(2 * REACH);
});
