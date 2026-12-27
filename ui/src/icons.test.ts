// @vitest-environment happy-dom
import { expect, test } from "vitest";
import { setIcon } from "./icons";

test("an icon button has a tooltip and an accessible name", () => {
  const button = document.createElement("button");
  setIcon(button, "soundOn", "Sound on");
  expect(button.title).toBe("Sound on");
  expect(button.getAttribute("aria-label")).toBe("Sound on");
  expect(button.querySelector("svg")!.getAttribute("aria-hidden")).toBe("true");
  expect(button.textContent).toBe("");
});

test("a new icon replaces the old icon", () => {
  const button = document.createElement("button");
  setIcon(button, "soundOn", "Sound on");
  const before = button.innerHTML;
  setIcon(button, "soundOff", "Sound off");
  expect(button.querySelectorAll("svg")).toHaveLength(1);
  expect(button.innerHTML).not.toBe(before);
  expect(button.title).toBe("Sound off");
});
