import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { KeyEvent, PadKey, Snapshot, Task, TaskEvent } from "./types";

export interface Api {
  state(): Promise<Snapshot>;
  save(key: PadKey, task: Task): Promise<void>;
  run(key: PadKey): Promise<void>;
  pickPath(): Promise<string | null>;
  setAutostart(enabled: boolean): Promise<void>;
  openFirmwareFolder(): Promise<void>;
  onKey(handler: (event: KeyEvent) => void): Promise<unknown>;
  onTask(handler: (event: TaskEvent) => void): Promise<unknown>;
}

const desktop: Api = {
  state: () => invoke("get_state"),
  save: (key, task) => invoke("save_task", { key, task }),
  run: (key) => invoke("run_key", { key }),
  pickPath: () => invoke("pick_path"),
  setAutostart: (enabled) => invoke("set_autostart", { enabled }),
  openFirmwareFolder: () => invoke("open_firmware_folder"),
  onKey: (handler) => listen<KeyEvent>("pad-key", (e) => handler(e.payload)),
  onTask: (handler) => listen<TaskEvent>("pad-task", (e) => handler(e.payload)),
};

/** Stand-in used when the page is opened in a browser with `npm run dev`. */
function preview(): Api {
  const chord = (key: string): Task["steps"] => [
    { type: "shortcut", chord: { modifiers: ["primary"], key } },
  ];
  const config: Snapshot["config"] = {
    version: 1,
    logo: {
      name: "Stack Overflow",
      steps: [{ type: "openUrl", url: "https://stackoverflow.com" }],
    },
    c: { name: "Kopyala", steps: chord("C") },
    v: { name: "Yapıştır", steps: chord("V") },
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
      setTimeout(() => task({ status: "done", key }), 300);
    },
    pickPath: async () => "C:\\Program Files\\Uygulama\\uygulama.exe",
    setAutostart: async () => {},
    openFirmwareFolder: async () => {},
    onKey: async () => {},
    onTask: async (handler) => {
      task = handler;
    },
  };
}

export const api: Api = isTauri() ? desktop : preview();
