import { chordLabels } from "./capture";
import { h } from "./dom";
import { t } from "./language";
import type { Decision, Proposal, Step, Task } from "./types";

/** The window can open while the user clicks or types. Ignore that input. */
const SAFE_DELAY = 1000;

interface Options {
  proposal: Proposal;
  current: Task;
  macos: boolean;
  answer(decision: Decision): Promise<void>;
  /** The dialog is gone, with an answer or without one. */
  closed(answered: boolean): void;
}

/** Asks the user about a task that a different program proposes. */
export function openApproval({ proposal, current, macos, answer, closed }: Options): void {
  const { key, task } = proposal;
  const problem = h("p", { className: "status failed", role: "status" });
  const reject = h("button", { type: "button" }, t("approval.reject"));
  const approve = h("button", { type: "button", className: "primary" }, t("approval.approve"));
  const buttons = [reject, approve];
  const enable = (enabled: boolean) => buttons.forEach((button) => (button.disabled = !enabled));
  let answered = false;

  const send = async (decision: Decision) => {
    enable(false);
    try {
      await answer(decision);
      answered = true;
      dialog.close();
    } catch (error) {
      problem.textContent = String(error);
      enable(true);
    }
  };
  reject.onclick = () => void send("rejected");
  approve.onclick = () => void send("approved");
  enable(false);
  setTimeout(() => enable(true), SAFE_DELAY);

  const later = h("button", { type: "button", className: "icon", aria: { label: t("approval.later") }, title: t("approval.later") }, "×");
  later.onclick = () => dialog.close();
  const name = key === "logo" ? t("editor.titleLogo") : t("editor.titleKey", { key: key.toUpperCase() });
  // The buttons are after the steps and there is no inner scroll area. Thus the
  // user goes past each step before an approval.
  const dialog = h(
    "dialog",
    { className: "guide approval" },
    h("header", {}, h("h2", { tabIndex: -1, autofocus: true }, t("approval.title", { key: name })), later),
    h("p", {}, t("approval.intro")),
    h("h3", {}, t("approval.new", { name: visible(task.name) })),
    steps(task, macos),
    h("details", {}, h("summary", {}, t("approval.current", { name: visible(current.name) })), steps(current, macos)),
    problem,
    h("div", { className: "actions" }, reject, approve),
  );
  dialog.onclose = () => {
    dialog.remove();
    closed(answered);
  };
  document.body.append(dialog);
  dialog.showModal();
}

function steps(task: Task, macos: boolean): HTMLElement {
  if (task.steps.length === 0) return h("p", { className: "empty" }, t("approval.empty"));
  return h(
    "ol",
    {},
    ...task.steps.map((step) =>
      h("li", {}, h("span", {}, t(`step.${step.type}`)), ...details(step, macos).map((line) => h("code", {}, visible(line)))),
    ),
  );
}

/** Returns all data of a step. Do not make it shorter: the user approves it. */
export function details(step: Step, macos: boolean): string[] {
  switch (step.type) {
    case "shortcut":
      return [chordLabels(step.chord, macos).join(" + ")];
    case "typeText":
      return [step.text];
    case "openUrl":
      return [step.url];
    case "openPath":
      return [step.path];
    case "runProgram":
      return [step.program, ...step.args];
    case "media":
      return [t(`media.${step.key}`)];
    case "wait":
      return [`${step.ms / 1000} ${t("field.seconds")}`];
  }
}

/**
 * Shows the code of each character that has no picture. Such a character can
 * change the direction of a text or hide a part of it.
 */
export function visible(text: string): string {
  return text.replace(/[^\P{C}\n\t]|[\u2028\u2029\u115f\u1160\u3164\uffa0]/gu, (c) => `\\u{${c.codePointAt(0)!.toString(16)}}`);
}
