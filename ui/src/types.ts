// The same types as in crates/stackkey-core.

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

export type Config = { version: number; language: string } & Record<PadKey, Task>;
/** A "factory" keyboard sends Ctrl, C and V. Its setup is necessary. */
export type Device = "v1" | "v2" | "factory";

export interface Snapshot {
  config: Config;
  notices: string[];
  autostart: boolean;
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
