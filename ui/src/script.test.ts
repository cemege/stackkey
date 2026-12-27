// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { Editor } from "./editor";
import type { ScriptReport, Step, Task } from "./types";

// These tests are for the script step only.

const script = (source: string): Step => ({ type: "runScript", language: "powershell", source, timeoutSeconds: 60 });
const task = (...steps: Step[]): Task => ({ name: "Script", steps });
const report = (stdout: string, stderr = "", cut = false): ScriptReport => ({ stdout, stderr, cut });

function setup(macos = false) {
  const handlers = {
    save: vi.fn(async (_key: string, _task: Task) => {}),
    run: vi.fn(),
    stop: vi.fn(),
    pickPath: vi.fn(async (): Promise<string | null> => null),
    close: vi.fn(),
    changed: vi.fn(),
  };
  const editor = new Editor(macos, handlers);
  document.body.replaceChildren(editor.element);
  const all = <T extends HTMLElement>(selector: string) => [...editor.element.querySelectorAll<T>(selector)];
  const type = (value: string, selector = ".source") => {
    const field = all<HTMLInputElement>(selector)[0]!;
    field.value = value;
    field.dispatchEvent(new Event("input"));
  };
  const testButton = () => all<HTMLButtonElement>(".actions button:not(.primary)")[0]!;
  return { editor, handlers, all, type, testButton };
}

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

test("a new script uses a language that the system always has", () => {
  for (const [macos, language] of [[false, "powershell"], [true, "shell"]] as const) {
    const { editor, all } = setup(macos);
    editor.open("c", task());
    const adder = all<HTMLSelectElement>(".adder")[0]!;
    adder.value = "runScript";
    adder.dispatchEvent(new Event("change"));
    expect(all<HTMLSelectElement>(".script select")[0]!.value).toBe(language);
  }
});

test("a language of a different system stays in the list", () => {
  const { editor, all } = setup(true);
  editor.open("c", task(script("ls")));
  expect(all<HTMLSelectElement>(".script select")[0]!.value).toBe("powershell");
});

test("changes of the source, language and time limit are saved together", async () => {
  const { editor, handlers, all, type } = setup();
  editor.open("c", task(script("old")));
  type("new\n  line");
  type("5", ".script input");
  const language = all<HTMLSelectElement>(".script select")[0]!;
  language.value = "python";
  language.dispatchEvent(new Event("change"));
  all("form")[0]!.dispatchEvent(new Event("submit", { cancelable: true }));
  expect(handlers.save.mock.lastCall![1].steps).toEqual([
    { type: "runScript", language: "python", source: "new\n  line", timeoutSeconds: 5 },
  ]);
});

test("a test saves the draft first and then runs the key", async () => {
  const { editor, handlers, type, testButton } = setup();
  editor.open("c", task(script("old")));
  type("new");
  expect(testButton().disabled).toBe(false);
  let finish = () => {};
  handlers.save.mockImplementationOnce(() => new Promise((resolve) => (finish = resolve)));
  testButton().click();
  await vi.advanceTimersByTimeAsync(0);
  expect(handlers.run).not.toHaveBeenCalled();
  finish();
  await vi.advanceTimersByTimeAsync(0);
  expect(handlers.run).toHaveBeenCalledExactlyOnceWith("c");
  expect(editor.hasDraft("c")).toBe(false);
});

test("a draft that is not saved does not run", async () => {
  const { editor, handlers, all, type, testButton } = setup();
  handlers.save.mockRejectedValueOnce("The script is empty.");
  editor.open("c", task(script("old")));
  type("");
  testButton().click();
  await vi.advanceTimersByTimeAsync(0);
  expect(handlers.run).not.toHaveBeenCalled();
  expect(all(".status")[0]!.textContent).toBe("The script is empty.");
  expect(editor.hasDraft("c")).toBe(true);
});

test("the button stops a long task, but does not change for a short one", () => {
  const { editor, handlers, testButton } = setup();
  editor.open("c", task(script("a")));
  editor.taskStarted();
  vi.advanceTimersByTime(100);
  editor.taskEnded("c", [report("a")]);
  vi.advanceTimersByTime(5000);
  testButton().click();
  expect(handlers.run).toHaveBeenCalledTimes(1);

  editor.taskStarted();
  vi.advanceTimersByTime(1000);
  testButton().click();
  expect(handlers.stop).toHaveBeenCalledTimes(1);
  expect(handlers.run).toHaveBeenCalledTimes(1);

  editor.taskEnded("c", []);
  testButton().click();
  expect(handlers.run).toHaveBeenCalledTimes(2);
});

test("each script shows its own output as plain text", () => {
  const { editor, all } = setup();
  editor.open("c", task(script("a"), { type: "wait", ms: 1 }, script("b"), script("c")));
  editor.taskEnded("c", [report("<b>one</b>\n"), report("", "bad\n", true)]);
  const [first, second, third] = all(".report");
  expect(first!.querySelector("pre")!.textContent).toBe("<b>one</b>\n");
  expect(first!.querySelector("b")).toBeNull();
  expect(second!.querySelector(".failed")!.textContent).toBe("bad\n");
  expect(second!.querySelectorAll("small")).toHaveLength(2);
  expect(third!.childElementCount).toBe(0);
});

test("the output stays while the user corrects the script, and belongs to its key", () => {
  const { editor, all, type } = setup();
  editor.open("c", task(script("a"), script("b")));
  editor.taskEnded("c", [report("one"), report("two")]);
  type("fixed");
  expect(all(".report pre")).toHaveLength(2);

  editor.open("v", task(script("x")));
  expect(all(".report pre")).toHaveLength(0);
  editor.open("c", task(script("a"), script("b")));
  expect(all(".report pre")).toHaveLength(2);

  // A step that moves must not get the output of a different step.
  all<HTMLButtonElement>(".step-head button:last-child")[0]!.click();
  expect(all(".report pre")).toHaveLength(0);
});

test("Tab writes spaces in the source, and Shift+Tab goes to the previous field", () => {
  const { editor, all } = setup();
  editor.open("c", task(script("ab")));
  const source = all<HTMLTextAreaElement>(".source")[0]!;
  source.setSelectionRange(1, 1);
  const press = (shiftKey: boolean) => {
    const event = new KeyboardEvent("keydown", { key: "Tab", shiftKey, cancelable: true });
    source.dispatchEvent(event);
    return event.defaultPrevented;
  };
  expect(press(true)).toBe(false);
  expect(source.value).toBe("ab");
  expect(press(false)).toBe(true);
  expect(source.value).toBe("a    b");
  expect(editor.hasDraft("c")).toBe(true);
});
