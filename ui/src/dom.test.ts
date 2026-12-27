// @vitest-environment happy-dom
import { expect, test } from "vitest";
import { h } from "./dom";

test("text from a user never becomes markup", () => {
  const element = h("p", {}, "<img src=x onerror=alert(1)>");
  expect(element.childElementCount).toBe(0);
  expect(element.textContent).toBe("<img src=x onerror=alert(1)>");
});

test("empty children are ignored and aria names become attributes", () => {
  const element = h("button", { type: "button", aria: { label: "Close" } }, null, false, "x");
  expect(element.childNodes).toHaveLength(1);
  expect(element.getAttribute("aria-label")).toBe("Close");
});
