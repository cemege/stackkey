// The same types as in crates/stackkey-core.
import type { Light } from "./light";

export const PAD_KEYS = ["logo", "c", "v"] as const;
export type PadKey = (typeof PAD_KEYS)[number];

export type Modifier = "primary" | "control" | "alt" | "shift" | "meta";
export interface Chord {
  modifiers: Modifier[];
  key: string;
}

export type MediaKey =
  | "playPause"
  | "next"
  | "previous"
  | "mute"
  | "volumeUp"
  | "volumeDown";

export type ScriptLanguage = "powershell" | "shell" | "applescript" | "python";

export type Step =
  | { type: "shortcut"; chord: Chord }
  | { type: "typeText"; text: string }
  | { type: "openUrl"; url: string }
  | { type: "openPath"; path: string }
  | { type: "runProgram"; program: string; args: string[] }
  | { type: "runScript"; language: ScriptLanguage; source: string; timeoutSeconds: number }
  | { type: "media"; key: MediaKey }
  | { type: "wait"; ms: number };

export interface Task {
  name: string;
  steps: Step[];
}

/** The part of the settings file that the window reads. */
export type Config = Record<PadKey, Task>;

/** The settings of the app, without the tasks. */
export interface Settings {
  language: string;
  autostart: boolean;
  /** The model makes sounds when the user clicks it. The real keys make no sound in the app. */
  sound: boolean;
  /** The lights of the model. */
  modelLight: Light;
}

export const MODELS = ["v2", "v1"] as const;
export type Model = (typeof MODELS)[number];
/** With the "factory" layout, the keyboard sends Ctrl, C and V. Its setup is necessary. */
export type Layout = "stackkey" | "factory";
export interface Device {
  /** A keyboard with its initial firmware does not tell its model. */
  model: Model | null;
  layout: Layout;
  /** The app has a newer version of the StackKey firmware. */
  outdated: boolean;
}

/** The firmware that the user selected for the keyboard. */
export interface FlashJob {
  model: Model;
  layout: Layout;
  /** The user told us that the bootloader that is connected now is The Key. */
  confirmed: boolean;
}

/** The step that a flash does now. The same types as in `flasher.rs`. */
export type FlashEvent =
  | { stage: "preparing" | "waiting" | "permission" | "erasing" | "starting" | "done" }
  | { stage: "writing" | "checking"; percent: number }
  | { stage: "failed"; reason: FlashProblem; detail: string };

export type FlashProblem =
  | "cancelled"
  | "unconfirmed"
  | "otherKeyboard"
  | "several"
  | "wrongModel"
  | "timeout"
  | "permission"
  | "driver"
  | "unreachable"
  | "interrupted"
  | "noReturn";

export interface Snapshot {
  config: Config;
  notices: string[];
  settings: Settings;
  device: Device | null;
  macos: boolean;
  /** The path of the command line for AI agents. */
  cli: string | null;
}

/** A task that a different program proposes for a key. */
export interface Proposal {
  id: string;
  key: PadKey;
  task: Task;
}
export type Decision = "approved" | "rejected";

export interface KeyEvent {
  key: PadKey;
  down: boolean;
}

/** The text that one script step wrote. */
export interface ScriptReport {
  stdout: string;
  stderr: string;
  /** The script wrote more. This is only the end. */
  cut: boolean;
}

/** `scripts` has one report for each script step that ran, in sequence. */
export type TaskEvent =
  | { status: "started"; key: PadKey }
  | { status: "done"; key: PadKey; scripts: ScriptReport[] }
  | { status: "failed"; key: PadKey; message: string; scripts: ScriptReport[] };
