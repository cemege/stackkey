import { expect, test } from "vitest";
import { chordFromEvent, chordLabels } from "./capture";

const press = (key: string, code: string, held: string[] = []) => ({
  key,
  code,
  ctrlKey: held.includes("ctrl"),
  altKey: held.includes("alt"),
  shiftKey: held.includes("shift"),
  metaKey: held.includes("meta"),
});

test("the same task uses Ctrl on Windows and Command on macOS", () => {
  const windows = chordFromEvent(press("c", "KeyC", ["ctrl"]), false);
  const mac = chordFromEvent(press("c", "KeyC", ["meta"]), true);
  expect(windows).toEqual({ modifiers: ["primary"], key: "C" });
  expect(mac).toEqual(windows);
  expect(chordLabels(windows!, false)).toEqual(["Ctrl", "C"]);
  expect(chordLabels(windows!, true)).toEqual(["⌘", "C"]);
});

test("the Windows key and the Mac Control key do not change", () => {
  expect(chordFromEvent(press("l", "KeyL", ["meta"]), false)?.modifiers).toEqual(["meta"]);
  expect(chordFromEvent(press("l", "KeyL", ["ctrl"]), true)?.modifiers).toEqual(["control"]);
});

test("a letter that is not in A to Z uses the position of the key", () => {
  expect(chordFromEvent(press("\u0131", "KeyI", ["ctrl"]), false)?.key).toBe("I");
  // On the Turkish F layout, the letter C is at the position of V.
  expect(chordFromEvent(press("c", "KeyV", ["ctrl"]), false)?.key).toBe("C");
});

test("a digit with Shift stays a digit", () => {
  expect(chordFromEvent(press("!", "Digit1", ["shift"]), false)).toEqual({
    modifiers: ["shift"],
    key: "1",
  });
});

test("a modifier without a key and the keys of the pad give no shortcut", () => {
  expect(chordFromEvent(press("Control", "ControlLeft", ["ctrl"]), false)).toBeNull();
  expect(chordFromEvent(press("F17", "F17"), false)).toBeNull();
});
