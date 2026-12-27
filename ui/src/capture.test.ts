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

test("the same task means Ctrl on Windows and Command on macOS", () => {
  const windows = chordFromEvent(press("c", "KeyC", ["ctrl"]), false);
  const mac = chordFromEvent(press("c", "KeyC", ["meta"]), true);
  expect(windows).toEqual({ modifiers: ["primary"], key: "C" });
  expect(mac).toEqual(windows);
  expect(chordLabels(windows!, false)).toEqual(["Ctrl", "C"]);
  expect(chordLabels(windows!, true)).toEqual(["⌘", "C"]);
});

test("the Windows key and the Mac Control key stay themselves", () => {
  expect(chordFromEvent(press("l", "KeyL", ["meta"]), false)?.modifiers).toEqual(["meta"]);
  expect(chordFromEvent(press("l", "KeyL", ["ctrl"]), true)?.modifiers).toEqual(["control"]);
});

test("Turkish letters fall back to the key's position", () => {
  expect(chordFromEvent(press("ı", "KeyI", ["ctrl"]), false)?.key).toBe("I");
  // Turkish F: the key in the C position types "ö" there, while "c" sits elsewhere.
  expect(chordFromEvent(press("c", "KeyV", ["ctrl"]), false)?.key).toBe("C");
});

test("shifted digits keep their number", () => {
  expect(chordFromEvent(press("!", "Digit1", ["shift"]), false)).toEqual({
    modifiers: ["shift"],
    key: "1",
  });
});

test("a modifier alone and the pad's own keys are ignored", () => {
  expect(chordFromEvent(press("Control", "ControlLeft", ["ctrl"]), false)).toBeNull();
  expect(chordFromEvent(press("F17", "F17"), false)).toBeNull();
});
