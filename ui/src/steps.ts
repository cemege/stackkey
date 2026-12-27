import type { MediaKey, ScriptLanguage, Step } from "./types";

export type StepType = Step["type"];

/** Makes a new step of each type. The panel shows the types in this sequence. */
export const NEW_STEP: Record<StepType, (macos: boolean) => Step> = {
  shortcut: () => ({ type: "shortcut", chord: { modifiers: ["primary"], key: "C" } }),
  openPath: () => ({ type: "openPath", path: "" }),
  openUrl: () => ({ type: "openUrl", url: "https://" }),
  typeText: () => ({ type: "typeText", text: "" }),
  runProgram: () => ({ type: "runProgram", program: "", args: [] }),
  runScript: (macos) => ({ type: "runScript", language: scriptLanguages(macos)[0]!, source: "", timeoutSeconds: 60 }),
  media: () => ({ type: "media", key: "playPause" }),
  wait: () => ({ type: "wait", ms: 500 }),
};
export const STEP_TYPES = Object.keys(NEW_STEP) as StepType[];

export const MEDIA_KEYS: MediaKey[] = ["playPause", "next", "previous", "mute", "volumeUp", "volumeDown"];

/** The script languages for this system. The first one is always installed. */
export const scriptLanguages = (macos: boolean): ScriptLanguage[] =>
  macos ? ["shell", "applescript", "python"] : ["powershell", "python"];

/** Tells if a step sends keys to the active window. Then a test starts later. */
export const needsFocus = (steps: Step[]): boolean =>
  steps.some((step) => step.type === "shortcut" || step.type === "typeText");
