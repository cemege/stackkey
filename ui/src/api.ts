import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { KeyEvent, PadKey, Snapshot, Task, TaskEvent } from "./types";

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
  onKey: (handler) => listen<KeyEvent>("pad-key", (e) => handler(e.payload)),
  onTask: (handler) => listen<TaskEvent>("pad-task", (e) => handler(e.payload)),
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
    onKey: async () => {},
    onTask: async (handler) => {
      task = handler;
    },
  };
}

export const api: Api = isTauri() ? desktop : preview();
