import { expect, test } from "vitest";
import { details, visible } from "./approval";
import { NEW_STEP, STEP_TYPES } from "./steps";

test("the user sees each argument of a program", () => {
  const step = { type: "runProgram", program: "/bin/x", args: ["a b", "--force"] } as const;
  expect(details({ ...step, args: [...step.args] }, false)).toEqual(["/bin/x", "a b", "--force"]);
});

test("each type of step has details", () => {
  for (const type of STEP_TYPES) expect(details(NEW_STEP[type](), false).length).toBeGreaterThan(0);
});

test("the shortcut uses the key names of the system", () => {
  const step = { type: "shortcut", chord: { modifiers: ["primary"], key: "C" } } as const;
  const shortcut = { ...step, chord: { ...step.chord, modifiers: [...step.chord.modifiers] } };
  expect(details(shortcut, false)).toEqual(["Ctrl + C"]);
  expect(details(shortcut, true)).toEqual(["⌘ + C"]);
});

test("characters without a picture become visible", () => {
  expect(visible("a\u202Eb\u200Bc\u2028d\u3164")).toBe("a\\u{202e}b\\u{200b}c\\u{2028}d\\u{3164}");
  for (const c of "\u00a0\u2800\u3000\ufe01\r") expect(visible(c)).toMatch(/^\\u\{/);
  expect(visible("Şarkı 😀\n\tğ")).toBe("Şarkı 😀\n\tğ");
});

test("line ends and tabs have a mark, because they press a key", () => {
  expect(details({ type: "typeText", text: "command\n" }, false)).toEqual(["command↵\n"]);
  expect(details({ type: "typeText", text: "a\tb" }, false)).toEqual(["a⇥\tb"]);
  expect(details({ type: "runProgram", program: "/bin/x", args: ["a\nb"] }, false)).toEqual(["/bin/x", "a↵\nb"]);
});
