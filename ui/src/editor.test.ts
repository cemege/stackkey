// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { Editor } from "./editor";
import type { Step, Task } from "./types";

// The tests find elements by class, id and position. They do not use the
// visible text, because the text changes with the language.

const text = (value: string): Step => ({ type: "typeText", text: value });
const wait = (ms: number): Step => ({ type: "wait", ms });
const task = (name: string, ...steps: Step[]): Task => ({ name, steps });

function setup() {
  const handlers = {
    save: vi.fn(async (_key: string, _task: Task) => {}),
    run: vi.fn(),
    stop: vi.fn(),
    pickPath: vi.fn(async (): Promise<string | null> => null),
    close: vi.fn(),
    changed: vi.fn(),
  };
  const editor = new Editor(false, handlers);
  document.body.replaceChildren(editor.element);
  const find = <T extends HTMLElement>(selector: string): T => {
    const element = editor.element.querySelector<T>(selector);
    if (!element) throw new Error(`${selector} is not in the panel`);
    return element;
  };
  const type = (selector: string, value: string) => {
    const field = find<HTMLInputElement>(selector);
    field.value = value;
    field.dispatchEvent(new Event("input"));
  };
  const submit = () => {
    find("form").dispatchEvent(new Event("submit", { cancelable: true }));
  };
  /** The buttons of one step: move up, move down, delete. */
  const stepButton = (step: number, button: number) =>
    editor.element.querySelectorAll(".steps > li")[step]!.querySelectorAll<HTMLButtonElement>(".step-head button")[button]!;
  return {
    editor,
    handlers,
    find,
    type,
    submit,
    stepButton,
    saveButton: () => find<HTMLButtonElement>(".actions .primary"),
    testButton: () => find<HTMLButtonElement>(".actions button:not(.primary)"),
    lastSaved: () => handlers.save.mock.lastCall![1],
  };
}

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

test("a new panel has nothing to save, and the saved task can be tested", () => {
  const { editor, saveButton, testButton } = setup();
  editor.open("c", task("Copy", wait(100)));
  expect(editor.element.inert).toBe(false);
  expect(saveButton().disabled).toBe(true);
  expect(testButton().disabled).toBe(false);
});

test("a change can be saved or tested, and a change back removes the draft", () => {
  const { editor, type, saveButton, testButton } = setup();
  editor.open("c", task("Copy", wait(100)));

  type("#task-name", "Copy all");
  expect(editor.hasDraft("c")).toBe(true);
  expect(saveButton().disabled).toBe(false);
  expect(testButton().disabled).toBe(false);

  type("#task-name", "Copy");
  expect(editor.hasDraft("c")).toBe(false);
  expect(saveButton().disabled).toBe(true);
});

test("a save sends the edited task and leaves the original object as it was", async () => {
  const { editor, type, submit, lastSaved, saveButton } = setup();
  const saved = task("Copy", text("a"));
  editor.open("c", saved);
  type(".steps textarea", "b");
  submit();
  await vi.runAllTimersAsync();

  expect(lastSaved()).toEqual(task("Copy", text("b")));
  expect(saved).toEqual(task("Copy", text("a")));
  expect(editor.hasDraft("c")).toBe(false);
  expect(saveButton().disabled).toBe(true);
});

test("text typed during a save stays as a draft", async () => {
  const { editor, handlers, type, submit, lastSaved, saveButton } = setup();
  let finish = () => {};
  handlers.save.mockImplementationOnce(() => new Promise((resolve) => (finish = resolve)));
  editor.open("c", task("Copy", wait(100)));
  type("#task-name", "First");
  submit();
  type("#task-name", "Second");
  finish();
  await vi.runAllTimersAsync();

  expect(editor.hasDraft("c")).toBe(true);
  expect(saveButton().disabled).toBe(false);
  submit();
  expect(lastSaved().name).toBe("Second");
});

test("a refused save shows the reason and keeps the draft", async () => {
  const { editor, handlers, type, submit, find, saveButton } = setup();
  handlers.save.mockRejectedValueOnce("The disk is full");
  editor.open("c", task("Copy", wait(100)));
  type("#task-name", "New");
  submit();
  await vi.runAllTimersAsync();

  expect(find(".status").classList).toContain("failed");
  expect(find(".status").textContent).toContain("The disk is full");
  expect(editor.hasDraft("c")).toBe(true);
  expect(saveButton().disabled).toBe(false);
});

test("each key keeps its own draft while another key is open", () => {
  const { editor, type, find } = setup();
  editor.open("c", task("Copy", wait(100)));
  type("#task-name", "Draft of C");
  editor.open("v", task("Paste", wait(100)));
  expect(find<HTMLInputElement>("#task-name").value).toBe("Paste");
  expect(editor.hasDraft("v")).toBe(false);

  editor.close();
  expect(editor.element.inert).toBe(true);
  editor.open("c", task("Copy", wait(100)));
  expect(find<HTMLInputElement>("#task-name").value).toBe("Draft of C");
});

test("steps can be added, moved and deleted", async () => {
  const { editor, find, stepButton, submit, lastSaved } = setup();
  editor.open("logo", task("Site", text("a"), text("b")));

  const adder = find<HTMLSelectElement>(".adder");
  adder.value = "wait";
  adder.dispatchEvent(new Event("change"));
  stepButton(2, 0).click(); // a, wait, b
  stepButton(0, 1).click(); // wait, a, b
  stepButton(2, 2).click(); // wait, a
  submit();
  expect(lastSaved().steps).toEqual([wait(500), text("a")]);
});

test("the first step cannot move up and the last cannot move down", () => {
  const { editor, stepButton } = setup();
  editor.open("logo", task("Site", text("a"), text("b")));
  expect(stepButton(0, 0).disabled).toBe(true);
  expect(stepButton(0, 1).disabled).toBe(false);
  expect(stepButton(1, 1).disabled).toBe(true);
});

test("a full task takes no more steps", () => {
  const { editor, find } = setup();
  editor.open("c", task("Long", ...Array.from({ length: 20 }, () => wait(1))));
  expect(find<HTMLSelectElement>(".adder").disabled).toBe(true);
});

test("each line of the parameter field is one argument", () => {
  const { editor, type, submit, lastSaved } = setup();
  const program = "/usr/bin/true";
  editor.open("c", task("Run", { type: "runProgram", program, args: [] }));
  type(".steps textarea", "--title\n\ntwo words\n");
  submit();
  expect(lastSaved().steps).toEqual([{ type: "runProgram", program, args: ["--title", "two words"] }]);
});

test("a wait is shown in seconds, and an empty field keeps the last value", () => {
  const { editor, type, find, submit, lastSaved } = setup();
  editor.open("c", task("Pause", wait(1500)));
  expect(find<HTMLInputElement>(".steps input").value).toBe("1.5");
  type(".steps input", "0.3");
  type(".steps input", "");
  submit();
  expect(lastSaved().steps).toEqual([wait(300)]);
});

test("a click on a shortcut records the next key press", () => {
  const { editor, find, submit, lastSaved } = setup();
  editor.open("c", task("Copy", { type: "shortcut", chord: { modifiers: ["primary"], key: "C" } }));
  const chord = find<HTMLButtonElement>(".chord");
  const press = (key: string, code: string, shiftKey = false) =>
    chord.dispatchEvent(new KeyboardEvent("keydown", { key, code, shiftKey, cancelable: true, bubbles: true }));

  press("x", "KeyX");
  expect(editor.hasDraft("c")).toBe(false);

  chord.click();
  press("Shift", "ShiftLeft", true);
  expect(chord.classList).toContain("listening");
  press("T", "KeyT", true);
  expect(chord.classList).not.toContain("listening");
  submit();
  expect(lastSaved().steps).toEqual([{ type: "shortcut", chord: { modifiers: ["shift"], key: "T" } }]);
});

test("a file picked for one key does not change another key", async () => {
  const { editor, handlers, find } = setup();
  let pick = (_path: string) => {};
  handlers.pickPath.mockImplementationOnce(() => new Promise((resolve) => (pick = resolve)));
  editor.open("c", task("Open", { type: "openPath", path: "/a" }));
  find(".pick").click();
  editor.open("v", task("Open too", { type: "openPath", path: "/b" }));
  pick("/c");
  await vi.runAllTimersAsync();
  expect(editor.hasDraft("c")).toBe(false);
  expect(editor.hasDraft("v")).toBe(false);
});

test("a test waits only when the task needs another window in front", () => {
  const { editor, handlers, testButton } = setup();
  editor.open("c", task("Pause", wait(1)));
  testButton().click();
  expect(handlers.run).toHaveBeenCalledExactlyOnceWith("c");

  editor.open("v", task("Type", text("a")));
  testButton().click();
  expect(handlers.run).toHaveBeenCalledTimes(1);
  vi.advanceTimersByTime(3000);
  expect(handlers.run).toHaveBeenLastCalledWith("v");
});

test("an approved task replaces the draft", () => {
  const { editor, type, find } = setup();
  editor.open("c", task("Copy", wait(100)));
  type("#task-name", "Draft");
  editor.discardDraft("c");
  editor.open("c", task("Approved", wait(1)));
  expect(editor.hasDraft("c")).toBe(false);
  expect(find<HTMLInputElement>("#task-name").value).toBe("Approved");
});
