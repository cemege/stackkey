import { Vector3 } from "three";
import { expect, test, vi } from "vitest";
import { Plug, PLUG_REACH } from "./plug";

function setup() {
  const changed = vi.fn();
  const plug = new Plug(changed);
  const wait = (seconds: number) => {
    for (let i = 0; i < seconds * 60; i++) plug.step(1 / 60);
  };
  return { plug, changed, wait };
}

test("a small pull does not disconnect the plug", () => {
  const { plug, changed, wait } = setup();
  plug.pull(new Vector3(0.3, 0, 0), 0.3);
  wait(1);
  expect(plug.connected).toBe(true);
  expect(plug.offset.z).toBeLessThan(0);
  plug.release();
  wait(1);
  expect(plug.offset.length()).toBeLessThan(0.001);
  expect(changed).not.toHaveBeenCalled();
});

test("a plug that is out stays where the user releases it", () => {
  const { plug, changed, wait } = setup();
  plug.pull(new Vector3(1, 0.5, -1), 1.2);
  expect(changed).toHaveBeenCalledExactlyOnceWith(false);
  plug.release();
  wait(3);
  expect(plug.connected).toBe(false);
  expect(plug.offset.x).toBeGreaterThan(0.8);
});

test("the plug does not go into the case and has a limit", () => {
  const { plug, wait } = setup();
  plug.pull(new Vector3(0, 0, 50), 50);
  wait(1);
  expect(plug.offset.z).toBeLessThan(-0.3);
  plug.pull(new Vector3(50, 0, 0), 50);
  wait(1);
  expect(plug.offset.length()).toBeLessThan(PLUG_REACH + 0.1);
});

test("the port pulls in a plug that is near it", () => {
  const { plug, changed, wait } = setup();
  plug.pull(new Vector3(1, 0, -1), 1.2);
  wait(1);
  plug.pull(new Vector3(0.2, 0, 0), 0.2);
  expect(plug.connected).toBe(false);
  wait(2);
  expect(plug.connected).toBe(true);
  expect(changed.mock.calls).toEqual([[false], [true]]);
});

test("a reset connects the plug, and it goes in straight", () => {
  const { plug, wait } = setup();
  plug.connect();
  expect(plug.connected).toBe(true);
  plug.pull(new Vector3(2, 1, -1), 2);
  wait(1);
  plug.release();
  plug.connect();
  for (let i = 0; i < 240; i++) {
    plug.step(1 / 60);
    if (Math.hypot(plug.offset.x, plug.offset.y) > 0.1) expect(plug.offset.z).toBeLessThan(-0.2);
  }
  expect(plug.connected).toBe(true);
  expect(plug.offset.length()).toBeLessThan(0.001);
});
