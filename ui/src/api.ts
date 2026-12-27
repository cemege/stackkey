import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Decision, KeyEvent, PadKey, Proposal, Snapshot, Task, TaskEvent } from "./types";

export interface Api {
  state(): Promise<Snapshot>;
  save(key: PadKey, task: Task): Promise<void>;
  run(key: PadKey): Promise<void>;
  /** Stops the task that runs now. */
  stop(): Promise<void>;
  pickPath(): Promise<string | null>;
  setAutostart(enabled: boolean): Promise<void>;
  setLanguage(tag: string): Promise<void>;
  openFirmwareFolder(): Promise<void>;
  proposals(): Promise<Proposal[]>;
  answer(id: string, decision: Decision): Promise<void>;
  onShown(handler: () => void): Promise<unknown>;
  onKey(handler: (event: KeyEvent) => void): Promise<unknown>;
  onTask(handler: (event: TaskEvent) => void): Promise<unknown>;
}

const desktop: Api = {
  state: () => invoke("get_state"),
  save: (key, task) => invoke("save_task", { key, task }),
  run: (key) => invoke("run_key", { key }),
  stop: () => invoke("stop_task"),
  pickPath: () => invoke("pick_path"),
  setAutostart: (enabled) => invoke("set_autostart", { enabled }),
  setLanguage: (tag) => invoke("set_language", { tag }),
  openFirmwareFolder: () => invoke("open_firmware_folder"),
  proposals: () => invoke("show_proposals"),
  answer: (id, decision) => invoke("answer_proposal", { id, decision }),
  onShown: (handler) => listen("window-shown", handler),
  onKey: (handler) => listen<KeyEvent>("pad-key", (e) => handler(e.payload)),
  onTask: (handler) => listen<TaskEvent>("pad-task", (e) => handler(e.payload)),
};

const SAMPLE_PROPOSAL: Proposal = {
  id: "sample",
  key: "c",
  task: {
    name: "Start work",
    steps: [
      { type: "runProgram", program: "C:\\Program Files\\Example\\example.exe", args: ["--open", "C:\\Projects\\my app"] },
      { type: "wait", ms: 1500 },
      { type: "shortcut", chord: { modifiers: ["primary", "shift"], key: "P" } },
      { type: "typeText", text: "Good morning" },
    ],
  },
};

/** Sample data. `npm run dev` shows the page in a browser, without the app. */
function preview(): Api {
  const chord = (key: string): Task["steps"] => [
    { type: "shortcut", chord: { modifiers: ["primary"], key } },
  ];
  const config: Snapshot["config"] = {
    version: 1,
    language: "en",
    logo: {
      name: "Stack Overflow",
      steps: [{ type: "openUrl", url: "https://stackoverflow.com" }],
    },
    c: { name: "Copy", steps: chord("C") },
    v: { name: "Paste", steps: chord("V") },
  };
  let task: (event: TaskEvent) => void = () => {};
  return {
    state: async () => ({
      config,
      notices: [],
      autostart: false,
      device: "factory",
      macos: false,
      cli: "C:\\Program Files\\StackKey\\stackkey-cli.exe",
    }),
    save: async (key, value) => {
      config[key] = value;
    },
    run: async (key) => {
      task({ status: "started", key });
      const scripts = config[key].steps
        .filter((step) => step.type === "runScript")
        .map(() => ({ stdout: "Sample output. A browser does not run scripts.\n", stderr: "", cut: false }));
      setTimeout(() => task({ status: "done", key, scripts }), 300);
    },
    stop: async () => {},
    pickPath: async () => "C:\\Program Files\\Example\\example.exe",
    setAutostart: async () => {},
    setLanguage: async () => {},
    openFirmwareFolder: async () => {},
    // `npm run dev` with ?proposal in the address shows the approval dialog.
    proposals: async () =>
      new URLSearchParams(location.search).has("proposal") ? [SAMPLE_PROPOSAL] : [],
    answer: async () => history.replaceState(null, "", location.pathname),
    onShown: async () => {},
    onKey: async () => {},
    onTask: async (handler) => {
      task = handler;
    },
  };
}

export const api: Api = isTauri() ? desktop : preview();
