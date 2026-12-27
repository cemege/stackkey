import { expect, test } from "vitest";
import { Spring } from "./spring";

test("a stiff spring settles on its target even at 10 frames a second", () => {
  const spring = new Spring(0, 1400, 34);
  spring.target = 1;
  for (let i = 0; i < 20; i++) {
    spring.step(0.1);
    expect(Math.abs(spring.value)).toBeLessThan(2);
  }
  expect(spring.value).toBeCloseTo(1, 4);
});
