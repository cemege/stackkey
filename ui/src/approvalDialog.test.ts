// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { openApproval } from "./approval";
import type { Decision, Proposal } from "./types";

const proposal: Proposal = {
  id: "1",
  key: "c",
  task: { name: "New", steps: [{ type: "runProgram", program: "/bin/x", args: ["--all"] }] },
};

function setup(answer = vi.fn(async (_decision: Decision) => {}), draft = false) {
  const closed = vi.fn();
  openApproval({ proposal, current: { name: "Old", steps: [] }, macos: false, draft, answer, closed });
  const dialog = document.querySelector("dialog")!;
  const [reject, approve] = dialog.querySelectorAll<HTMLButtonElement>(".actions button");
  return { answer, closed, dialog, reject: reject!, approve: approve! };
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  vi.useRealTimers();
  document.body.replaceChildren();
});

test("the dialog shows all data and ignores the first clicks", () => {
  const { answer, dialog, reject, approve } = setup();
  expect([...dialog.querySelectorAll("ol code")].map((code) => code.textContent)).toEqual(["/bin/x", "--all"]);
  expect(approve.disabled && reject.disabled).toBe(true);
  approve.click();
  expect(answer).not.toHaveBeenCalled();
  vi.advanceTimersByTime(1000);
  expect(approve.disabled || reject.disabled).toBe(false);
});

test("each button sends its answer and closes the dialog", async () => {
  for (const [name, decision] of [["reject", "rejected"], ["approve", "approved"]] as const) {
    const { answer, closed, [name]: button } = setup();
    vi.advanceTimersByTime(1000);
    button.click();
    await vi.waitFor(() => expect(closed).toHaveBeenCalledWith(true));
    expect(answer.mock.calls).toEqual([[decision]]);
    expect(document.querySelector("dialog")).toBeNull();
  }
});

test("a closed dialog is not an answer", async () => {
  const { answer, closed, dialog } = setup();
  dialog.querySelector<HTMLButtonElement>("header button")!.click();
  await vi.waitFor(() => expect(closed).toHaveBeenCalledWith(false));
  expect(answer).not.toHaveBeenCalled();
});

test("the dialog stays open and shows the error if the app cannot save", async () => {
  const { closed, dialog, approve } = setup(vi.fn(async () => Promise.reject("disk full")));
  vi.advanceTimersByTime(1000);
  approve.click();
  await vi.waitFor(() => expect(dialog.querySelector(".failed")!.textContent).toBe("disk full"));
  expect(approve.disabled).toBe(false);
  expect(closed).not.toHaveBeenCalled();
});

test("the dialog tells the user that an approval removes a draft", () => {
  const paragraphs = (draft: boolean) => {
    const { dialog } = setup(undefined, draft);
    const count = dialog.querySelectorAll("p").length;
    dialog.remove();
    return count;
  };
  expect(paragraphs(true)).toBe(paragraphs(false) + 1);
});
